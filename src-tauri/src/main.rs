#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod audio;
mod bridge;
mod devices;
mod dsp;

use serde::Serialize;
use std::sync::{
    atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering::Relaxed},
    Arc, Mutex,
};
use tauri::{Manager, State};
#[derive(Default, Clone, Serialize)]
struct Status {
    model: String,
    note: String,
    live: bool,
    missing: bool,
    routed: bool,
}
#[derive(Default)]
struct Shared {
    status: Mutex<Status>,
    trim: AtomicI32,
    cut: AtomicU32,
    muted: AtomicBool,
    peaks: [AtomicU32; 2],
    stop: AtomicBool,
    refresh: AtomicBool,
    wake: tokio::sync::Notify,
    adb_report: Mutex<String>,
    route: Mutex<String>,
    server_log: Mutex<String>,
    repair: AtomicBool,
}
impl Shared {
    fn status(&self, model: &str, note: &str, live: bool, missing: bool) {
        *self.status.lock().unwrap() = Status {
            model: model.into(),
            note: note.into(),
            live,
            missing,
            routed: live && !missing,
        };
        if !live {
            for peak in &self.peaks {
                peak.store(0, Relaxed)
            }
        }
    }
}
#[tauri::command]
fn snapshot(s: State<'_, Arc<Shared>>) -> (Status, [f32; 2]) {
    let status = s.status.lock().unwrap().clone();
    let levels = std::array::from_fn(|i| {
        let v = f32::from_bits(s.peaks[i].swap(0, Relaxed));
        (20. * v.max(0.001).log10()).clamp(-60., 0.)
    });
    (status, levels)
}
#[tauri::command]
fn controls(s: State<'_, Arc<Shared>>, trim: i32, cut: u32, muted: bool) -> Result<(), String> {
    if !(-240..=240).contains(&trim) || ![0, 80, 120].contains(&cut) {
        return Err("Geçersiz ses ayarı".into());
    }
    s.trim.store(trim, Relaxed);
    s.cut.store(cut, Relaxed);
    s.muted.store(muted, Relaxed);
    Ok(())
}
#[tauri::command]
fn refresh_usb(s: State<'_, Arc<Shared>>) {
    s.refresh.store(true, Relaxed);
    s.wake.notify_one();
}
#[tauri::command]
fn repair_usb(s: State<'_, Arc<Shared>>) {
    s.repair.store(true, Relaxed);
    refresh_usb(s);
}
#[tauri::command]
fn output_names() -> Result<Vec<String>, String> {
    audio::names().map_err(|e| e.to_string())
}
#[tauri::command]
fn choose_output(s: State<'_, Arc<Shared>>, name: String) -> Result<(), String> {
    if !name.is_empty() && !audio::names().map_err(|e| e.to_string())?.contains(&name) {
        return Err("Çıkış aygıtı artık mevcut değil.".into());
    }
    *s.route.lock().unwrap() = name;
    refresh_usb(s);
    Ok(())
}
#[tauri::command]
async fn device_report(app: tauri::AppHandle) -> Result<String, String> {
    let shared = app.state::<Arc<Shared>>();
    let adb = shared.adb_report.lock().unwrap().clone();
    let log = shared.server_log.lock().unwrap().clone();
    let state = shared.status.lock().unwrap().clone();
    let outputs = audio::names().unwrap_or_default().join("\n");
    let sys = std::path::PathBuf::from(std::env::var_os("SystemRoot").ok_or("SystemRoot eksik")?);
    let mut cmd =
        tokio::process::Command::new(sys.join("System32/WindowsPowerShell/v1.0/powershell.exe"));
    cmd.creation_flags(0x08000000).kill_on_drop(true).args(["-NoProfile","-NonInteractive","-Command",
        r#"[Console]::OutputEncoding=[Text.UTF8Encoding]::new(); $ErrorActionPreference='Stop'; Get-PnpDevice -PresentOnly | Where-Object { $_.InstanceId -like 'USB*' -and ($_.InstanceId -like '*VID_04E8*' -or $_.FriendlyName -match 'ADB|Galaxy|Android|MTP') } | ForEach-Object { '{0} | {1} | {2}' -f $_.Status,$_.Class,$_.FriendlyName }"#]);
    let pnp = match tokio::time::timeout(std::time::Duration::from_secs(15), cmd.output()).await {
        Ok(Ok(o)) if o.status.success() => String::from_utf8_lossy(&o.stdout).trim().to_string(),
        _ => "Windows aygıt sorgusu tamamlanamadı.".into(),
    };
    let pnp = if pnp.is_empty() {
        "Eşleşen USB aygıtı bulunamadı."
    } else {
        &pnp
    };
    Ok(format!("ADB (son tarama)\n{adb}\n\nWindows USB aygıtları\n{pnp}\n\nDurum\n{}\n\nWindows ses çıkışları\n{outputs}\n\nAndroid sunucusu\n{log}",state.note))
}
#[tauri::command]
fn samsung_driver() -> Result<(), String> {
    let win = std::env::var_os("SystemRoot").ok_or("SystemRoot eksik")?;
    std::process::Command::new(std::path::PathBuf::from(win).join("explorer.exe"))
        .arg("https://developer.samsung.com/android-usb-driver")
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}
#[tauri::command]
fn download_driver() -> Result<(), String> {
    let explorer = std::path::PathBuf::from(
        std::env::var_os("SystemRoot").ok_or("Windows dizini bulunamadı")?,
    )
    .join("explorer.exe");
    std::process::Command::new(explorer)
        .arg("https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack46.zip")
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}
fn main() {
    let state = Arc::new(Shared::default());
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .manage(state.clone())
        .invoke_handler(tauri::generate_handler![
            snapshot,
            controls,
            download_driver,
            refresh_usb,
            device_report,
            samsung_driver,
            choose_output,
            output_names,
            repair_usb
        ])
        .setup(|app| {
            let resources = app.path().resource_dir()?.join("resources");
            let s = app.state::<Arc<Shared>>().inner().clone();
            let handle = std::thread::Builder::new()
                .name("usb-audio".into())
                .spawn(move || {
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .expect("Tokio");
                    rt.block_on(bridge::watch(resources, s));
                })?;
            app.manage(Mutex::new(Some(handle)));
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("USB Audio Studio");
    app.run(move |app, event| {
        if matches!(event, tauri::RunEvent::Exit) {
            state.stop.store(true, Relaxed);
            let thread = app.state::<Mutex<Option<std::thread::JoinHandle<()>>>>();
            let handle = thread.lock().unwrap().take();
            if let Some(h) = handle {
                let _ = h.join();
            }
        }
    });
}
