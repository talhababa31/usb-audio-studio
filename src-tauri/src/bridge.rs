use crate::{audio, Shared};
use anyhow::{anyhow,bail,Context,Result};
use std::{path::{Path,PathBuf},process::Stdio,sync::{Arc,atomic::Ordering::Relaxed},time::Duration};
use tokio::{io::AsyncReadExt,net::{TcpListener,TcpStream},process::Command,time::{sleep,timeout}};
const SECOND:Duration=Duration::from_secs(1);

fn command(adb:&Path)->Command {
    let mut c=Command::new(adb);
    c.creation_flags(0x08000000).kill_on_drop(true).stdin(Stdio::null());
    c
}
async fn run(adb:&Path,args:&[&str])->Result<String>{
    let result=timeout(SECOND*8,command(adb).args(args).output()).await.context("ADB zaman aşımı")??;
    if !result.status.success(){bail!("{}",String::from_utf8_lossy(&result.stderr).trim())}
    Ok(String::from_utf8_lossy(&result.stdout).trim().to_owned())
}
struct Link<'a> {adb:&'a Path, serial:&'a str}
impl Link<'_>{
    async fn call(&self,args:&[&str])->Result<String>{
        let mut full=vec!["-s",self.serial];
        full.extend_from_slice(args);
        run(self.adb,&full).await
    }
}

async fn pump(mut socket:TcpStream,out:&audio::Output,s:&Shared,model:&str)->Result<()>{
    let mut buf=[0u8;4100];
    let mut carry=0;
    let mut live=false;
    loop {
        if s.stop.load(Relaxed)||s.refresh.load(Relaxed){return Ok(())}
        if out.failed.load(Relaxed){bail!("Windows ses çıkışını yeniden açıyor…")}
        let n=timeout(SECOND*4,socket.read(&mut buf[carry..])).await
            .context("Mikrofon veri göndermiyor. Telefonun kilidini ve mikrofon erişimini kontrol edin.")??;
        if n==0 {bail!("USB ses bağlantısı kapandı.")}
        let total=carry+n;
        let end=total/4*4;
        for f in buf[..end].chunks_exact(4) {
            let sample=|lo,hi| i16::from_le_bytes([lo,hi]) as f32/32768.;
            out.queue.force_push([sample(f[0],f[1]),sample(f[2],f[3])]);
        }
        if !live && end>0 {
            s.status(model,"Mikrofon aktif",true,false);
            live=true;
        }
        buf.copy_within(end..total,0);
        carry=total-end;
    }
}
async fn session(link:&Link<'_>,resources:&Path,model:&str,dev:cpal::Device,s:Arc<Shared>)->Result<()> {
    let listener=TcpListener::bind(("127.0.0.1",0)).await?;
    let port=listener.local_addr()?.port();
    let id=format!("{:08x}",((std::process::id()<<12)^u32::from(port)) & 0x7fffffff);
    let name=format!("localabstract:scrcpy_{id}");
    let target=format!("tcp:{port}");
    let jar="/data/local/tmp/usb-audio-studio-v3.3.1.jar";
    let local=resources.join("scrcpy-server");
    link.call(&["push",local.to_str().context("Geçersiz kaynak yolu")?,jar]).await?;
    let result=async {
        link.call(&["reverse","--no-rebind",&name,&target]).await?;
        let mut child=command(link.adb).args(["-s",link.serial,"shell",
            &format!("CLASSPATH={jar}"),"app_process","/","com.genymobile.scrcpy.Server","3.3.1",
            &format!("scid={id}"),"video=false","control=false","audio=true","audio_source=mic",
            "audio_codec=raw","raw_stream=true","cleanup=false","tunnel_forward=false"])
            .stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
        let result=async {
            let socket=tokio::select!{
                r=timeout(SECOND*8,listener.accept())=>r.context("scrcpy yanıt vermedi. Telefon kilidini açın.")??.0,
                r=child.wait()=>return Err(anyhow!("scrcpy başlatılamadı ({})",r?)),
            };
            let out=audio::start(dev,s.clone())?;
            pump(socket,&out,&s,model).await
        }.await;
        let _=child.kill().await;
        let _=link.call(&["reverse","--remove",&name]).await;
        result
    }.await;
    let _=link.call(&["shell","rm","-f",jar]).await;
    result
}
async fn poll(resources:&Path,s:Arc<Shared>)->Result<()>{
    let adb=resources.join("adb.exe");
    if !adb.is_file(){bail!("ADB paketi eksik. Windows kurucusunu yeniden çalıştırın.")}
    let list=match run(&adb,&["devices","-l"]).await {
        Ok(v)=>v,
        Err(e)=>{*s.adb_report.lock().unwrap()=e.to_string();return Err(e.context("ADB taraması başarısız"));}
    };
    *s.adb_report.lock().unwrap()=list.clone();
    let devices=crate::devices::usb_list(&list);
    let ready:Vec<_>=devices.iter().filter(|d| d.state=="device").collect();
    let cable=audio::cable();
    let missing=matches!(&cable, Ok(None));
    let serial=match ready.as_slice() {
        [one]=>one.serial,
        []=>{
            let msg=if devices.iter().any(|d|matches!(d.state,"unauthorized"|"authorizing")) {
                "Telefon bulundu. Kilidi açın ve USB hata ayıklama için bu bilgisayara izin verin."
            }else if devices.is_empty(){
                "ADB telefonu görmüyor. Bağlantı menüsünden Windows USB tanısını çalıştırın."
            }else{
                "Telefon bulundu ancak ADB hazır değil. Normal Android ekranını açıp kabloyu yeniden takın."
            };
            s.status("",msg,false,missing);return Ok(())
        }
        _=>{s.status("","Birden fazla yetkili USB cihazı bulundu. Kullanacağınız telefonu bağlı bırakın.",false,missing);return Ok(())}
    };
    let link=Link{adb:&adb,serial:&serial};
    let model=link.call(&["shell","getprop","ro.product.model"]).await?;
    let model=if model.starts_with("SM-A155")||model.starts_with("SM-A156") {"Samsung Galaxy A15"}else{&model};
    let Some(dev)=cable? else{s.status(model,"Ses aktarımı için VB-CABLE sürücüsünü kurun.",false,true);return Ok(())};
    let sdk=link.call(&["shell","getprop","ro.build.version.sdk"]).await?;
    if sdk.parse::<u32>().unwrap_or_default()<30 {s.status(model,"Android 11 veya üzeri gerekli.",false,false);return Ok(())}
    s.status(model,"Mikrofon açılıyor…",false,false);
    if let Err(e)=session(&link,resources,model,dev,s.clone()).await {
        s.status(model,&e.to_string(),false,false);
        sleep(SECOND).await;
    }
    Ok(())
}
pub async fn watch(resources:PathBuf,s:Arc<Shared>) {
    while !s.stop.load(Relaxed) {
        s.refresh.store(false,Relaxed);
        if let Err(e)=poll(&resources,s.clone()).await {s.status("",&format!("{e:#}"),false,false)}
        tokio::select!{_=sleep(SECOND)=>{},_=s.wake.notified()=>{}}
    }
}
