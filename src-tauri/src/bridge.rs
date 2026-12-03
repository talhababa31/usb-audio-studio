use crate::{audio, Shared};
use anyhow::{anyhow, bail, Context, Result};
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    sync::{atomic::Ordering::Relaxed, Arc},
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, BufReader},
    net::{TcpListener, TcpStream},
    process::Command,
    time::{sleep, timeout},
};
const SECOND: Duration = Duration::from_secs(1);

fn command(adb: &Path) -> Command {
    let mut c = Command::new(adb);
    c.creation_flags(0x08000000)
        .kill_on_drop(true)
        .stdin(Stdio::null());
    c
}
async fn run(adb: &Path, args: &[&str]) -> Result<String> {
    let result = timeout(SECOND * 8, command(adb).args(args).output())
        .await
        .context("ADB zaman aşımı")??;
    if !result.status.success() {
        bail!("{}", String::from_utf8_lossy(&result.stderr).trim())
    }
    Ok(String::from_utf8_lossy(&result.stdout).trim().to_owned())
}
struct Link<'a> {
    adb: &'a Path,
    serial: &'a str,
}
impl Link<'_> {
    async fn call(&self, args: &[&str]) -> Result<String> {
        let mut full = vec!["-s", self.serial];
        full.extend_from_slice(args);
        run(self.adb, &full).await
    }
}

async fn collect_log<R: AsyncRead + Unpin>(source: R, shared: Arc<Shared>) {
    let mut lines = BufReader::new(source).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        let mut log = shared.server_log.lock().unwrap();
        if log.len() > 6000 {
            log.clear();
        }
        log.push_str(&line);
        log.push('\n');
    }
}
async fn pump(
    mut socket: TcpStream,
    mut out: Option<audio::Output>,
    s: &Shared,
    model: &str,
    mut reason: String,
) -> Result<()> {
    let mut buf = [0u8; 4100];
    let mut carry = 0;
    let mut live = false;
    loop {
        if s.stop.load(Relaxed) || s.refresh.load(Relaxed) {
            return Ok(());
        }
        if out.as_ref().is_some_and(|o| o.failed.load(Relaxed)) {
            out = None;
            live = false;
            reason = "Windows ses çıkışı kesildi. Ayarlar’dan çıkışı seçip Yenile’ye basın.".into();
        }
        let n = timeout(SECOND * 4, socket.read(&mut buf[carry..]))
            .await
            .context(
                "Mikrofon veri göndermiyor. Telefonun kilidini ve mikrofon erişimini kontrol edin.",
            )??;
        if n == 0 {
            bail!("USB ses bağlantısı kapandı.")
        }
        let total = carry + n;
        let end = total / 4 * 4;
        for f in buf[..end].chunks_exact(4) {
            let sample = |lo, hi| i16::from_le_bytes([lo, hi]) as f32 / 32768.;
            let frame = [sample(f[0], f[1]), sample(f[2], f[3])];
            if let Some(output) = &out {
                output.queue.force_push(frame);
            } else {
                for (slot, v) in s.peaks.iter().zip(frame) {
                    slot.fetch_max(v.abs().to_bits(), Relaxed);
                }
            }
        }
        if !live && end > 0 {
            if out.is_some() {
                s.status(model, "Ses Windows çıkışına aktarılıyor.", true, false);
            } else {
                s.status(model, &reason, true, true);
            }
            live = true;
        }
        buf.copy_within(end..total, 0);
        carry = total - end;
    }
}
async fn session(
    link: &Link<'_>,
    resources: &Path,
    model: &str,
    dev: Result<Option<cpal::Device>>,
    s: Arc<Shared>,
) -> Result<()> {
    s.server_log.lock().unwrap().clear();
    let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
    let port = listener.local_addr()?.port();
    let id = format!(
        "{:08x}",
        ((std::process::id() << 12) ^ u32::from(port)) & 0x7fffffff
    );
    let name = format!("localabstract:scrcpy_{id}");
    let target = format!("tcp:{port}");
    let jar = "/data/local/tmp/usb-audio-studio-v3.3.4.jar";
    let local = resources.join("scrcpy-server");
    link.call(&["push", local.to_str().context("Geçersiz kaynak yolu")?, jar])
        .await?;
    let result=async {
        link.call(&["reverse","--no-rebind",&name,&target]).await?;
        let mut child=command(link.adb).args(["-s",link.serial,"shell",
            &format!("CLASSPATH={jar}"),"app_process","/","com.genymobile.scrcpy.Server","3.3.4",
            &format!("scid={id}"),"video=false","control=false","audio=true","audio_source=mic",
            "audio_codec=raw","raw_stream=true","cleanup=false","tunnel_forward=false"])
            .stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
        if let Some(o)=child.stdout.take(){tokio::spawn(collect_log(o,s.clone()));}
        if let Some(e)=child.stderr.take(){tokio::spawn(collect_log(e,s.clone()));}
        let result=async {
            let socket=tokio::select!{
                r=timeout(SECOND*8,listener.accept())=>r.context("scrcpy yanıt vermedi. Telefon kilidini açın.")??.0,
                r=child.wait()=>return Err(anyhow!("scrcpy başlatılamadı ({})",r?)),
            };
            let route=dev.and_then(|candidate|candidate.map(|d|audio::start(d,s.clone())).transpose());
            let (out,reason)=match route {
                Ok(Some(out))=>(Some(out),String::new()),
                Ok(None)=>(None,"Mikrofon aktif. Windows için Ayarlar’dan çıkış seçin veya VB-CABLE kurun.".into()),
                Err(e)=>(None,format!("Mikrofon aktif. Windows çıkışı açılamadı: {e}")),
            };
            pump(socket,out,&s,model,reason).await
        }.await;
        let _=child.kill().await;
        let _=link.call(&["reverse","--remove",&name]).await;
        result
    }.await;
    let _ = link.call(&["shell", "rm", "-f", jar]).await;
    result
}
async fn poll(resources: &Path, s: Arc<Shared>) -> Result<()> {
    let adb = resources.join("adb.exe");
    if !adb.is_file() {
        bail!("ADB paketi eksik. Windows kurucusunu yeniden çalıştırın.")
    }
    if s.repair.swap(false, Relaxed) {
        s.status("", "ADB bağlantısı onarılıyor…", false, false);
        run(&adb, &["kill-server"]).await?;
        run(&adb, &["start-server"]).await?;
    }
    let list = match run(&adb, &["devices", "-l"]).await {
        Ok(v) => v,
        Err(e) => {
            *s.adb_report.lock().unwrap() = e.to_string();
            return Err(e.context("ADB taraması başarısız"));
        }
    };
    *s.adb_report.lock().unwrap() = list.clone();
    let devices = crate::devices::usb_list(&list);
    let ready: Vec<_> = devices.iter().filter(|d| d.state == "device").collect();
    let selected = s.route.lock().unwrap().clone();
    let cable = audio::cable(&selected);
    let missing = matches!(&cable, Ok(None));
    let serial = match ready.as_slice() {
        [one] => one.serial,
        [] => {
            let msg = if devices
                .iter()
                .any(|d| matches!(d.state, "unauthorized" | "authorizing"))
            {
                "Telefon bulundu. Kilidi açın ve USB hata ayıklama için bu bilgisayara izin verin."
            } else if devices.is_empty() {
                "ADB telefonu görmüyor. Bağlantı menüsünden Windows USB tanısını çalıştırın."
            } else {
                "Telefon bulundu ancak ADB hazır değil. Normal Android ekranını açıp kabloyu yeniden takın."
            };
            s.status("", msg, false, missing);
            return Ok(());
        }
        _ => {
            s.status(
                "",
                "Birden fazla yetkili USB cihazı bulundu. Kullanacağınız telefonu bağlı bırakın.",
                false,
                missing,
            );
            return Ok(());
        }
    };
    let link = Link {
        adb: &adb,
        serial: &serial,
    };
    let model = link.call(&["shell", "getprop", "ro.product.model"]).await?;
    let model = if model.starts_with("SM-A155") || model.starts_with("SM-A156") {
        "Samsung Galaxy A15"
    } else {
        &model
    };

    let sdk = link
        .call(&["shell", "getprop", "ro.build.version.sdk"])
        .await?;
    if sdk.parse::<u32>().unwrap_or_default() < 30 {
        s.status(model, "Android 11 veya üzeri gerekli.", false, false);
        return Ok(());
    }
    s.status(model, "Mikrofon açılıyor…", false, false);
    if let Err(e) = session(&link, resources, model, cable, s.clone()).await {
        s.status(model, &e.to_string(), false, false);
        sleep(SECOND).await;
    }
    Ok(())
}
pub async fn watch(resources: PathBuf, s: Arc<Shared>) {
    while !s.stop.load(Relaxed) {
        s.refresh.store(false, Relaxed);
        if let Err(e) = poll(&resources, s.clone()).await {
            s.status("", &format!("{e:#}"), false, false)
        }
        tokio::select! {_=sleep(SECOND)=>{},_=s.wake.notified()=>{}}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncWriteExt;

    #[test]
    fn mic_data_arrives_without_windows_output_and_survives_split_frames() {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(async {
                let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
                let mut sender = TcpStream::connect(listener.local_addr().unwrap())
                    .await
                    .unwrap();
                let (receiver, _) = listener.accept().await.unwrap();
                let state = Shared::default();
                let send = async {
                    sender.write_all(&[0, 64, 0]).await.unwrap();
                    sleep(Duration::from_millis(15)).await;
                    sender.write_all(&[32]).await.unwrap();
                    sender.shutdown().await.unwrap();
                };
                let (_, result) = tokio::join!(
                    send,
                    pump(receiver, None, &state, "Test USB", "Çıkış yok".into())
                );
                assert!(result.is_err());
                let status = state.status.lock().unwrap();
                assert!(status.live);
                assert!(!status.routed);
                assert_eq!(f32::from_bits(state.peaks[0].load(Relaxed)), 0.5);
                assert_eq!(f32::from_bits(state.peaks[1].load(Relaxed)), 0.25);
            });
    }
}
