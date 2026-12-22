mod chord;
#[cfg(target_os = "windows")]
mod guard;
#[cfg(target_os = "macos")]
#[path = "guard_macos.rs"]
mod guard;
#[cfg(target_os = "linux")]
#[path = "guard_linux.rs"]
mod guard;
#[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
mod input;
#[cfg(target_os = "windows")]
mod touchpad;
#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
mod guard {
    use crate::chord::Chord;
    use tauri::{AppHandle, WebviewWindow};

    pub fn preflight() -> Result<(), String> {
        Ok(())
    }

    pub fn start(_chord: Chord, _app: AppHandle, _window: WebviewWindow) -> Result<(), String> {
        Err("Il blocco di mouse e tastiera è disponibile solo su Windows, macOS e Linux.".into())
    }
}

use chord::Chord;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

static LOCKED: AtomicBool = AtomicBool::new(false);

fn restore_window(window: &WebviewWindow) {
    let _ = window.set_always_on_top(false);
    let _ = window.set_fullscreen(false);
    let _ = window.set_focus();
}

/// Chiamata dal thread di guardia quando gli hook sono stati rimossi.
pub(crate) fn release_lock(app: &AppHandle, window: &WebviewWindow, reason: &'static str) {
    restore_window(window);
    LOCKED.store(false, Ordering::SeqCst);
    let _ = app.emit("guard-unlocked", reason);
}

const RELEASES_URL: &str = "https://github.com/federico-fabiani/keep-nene-busy/releases/latest";

#[tauri::command]
fn open_release_page() -> Result<(), String> {
    let mut command = if cfg!(target_os = "windows") {
        let mut c = std::process::Command::new("cmd");
        c.args(["/C", "start", "", RELEASES_URL]);
        c
    } else if cfg!(target_os = "macos") {
        let mut c = std::process::Command::new("open");
        c.arg(RELEASES_URL);
        c
    } else {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(RELEASES_URL);
        c
    };
    command
        .spawn()
        .map(|_| ())
        .map_err(|err| format!("Impossibile aprire il browser: {err}"))
}

#[tauri::command]
fn lock_screen(chord: Vec<String>, app: AppHandle) -> Result<(), String> {
    let chord = Chord::parse(&chord)?;
    // Su macOS chiede qui i permessi, prima di entrare in fullscreen.
    guard::preflight()?;
    if LOCKED.swap(true, Ordering::SeqCst) {
        return Err("Il blocco è già attivo.".into());
    }

    let Some(window) = app.get_webview_window("main") else {
        LOCKED.store(false, Ordering::SeqCst);
        return Err("Finestra principale non trovata.".into());
    };

    let prepared = window
        .set_fullscreen(true)
        .and_then(|_| window.set_always_on_top(true))
        .and_then(|_| window.set_focus());
    if let Err(err) = prepared {
        restore_window(&window);
        LOCKED.store(false, Ordering::SeqCst);
        return Err(format!("Impossibile attivare lo schermo intero: {err}"));
    }

    match guard::start(chord, app.clone(), window.clone()) {
        Ok(()) => Ok(()),
        Err(err) => {
            restore_window(&window);
            LOCKED.store(false, Ordering::SeqCst);
            Err(err)
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(target_os = "windows")]
    touchpad::recover();
    tauri::Builder::default()
        // Senza questo, tao registra i Raw Input e Windows smette di consegnare
        // gli eventi WH_KEYBOARD_LL quando la nostra WebView2 ha il focus.
        .device_event_filter(tauri::DeviceEventFilter::Always)
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .invoke_handler(tauri::generate_handler![lock_screen, open_release_page])
        .run(tauri::generate_context!())
        .expect("errore nell'avvio di Nene Busy");
}
