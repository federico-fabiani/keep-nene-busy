mod chord;
mod detect;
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
mod sound;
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
use serde::Serialize;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use tauri_plugin_autostart::ManagerExt as AutostartExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

static LOCKED: AtomicBool = AtomicBool::new(false);
static LOCK_REQUESTED: AtomicBool = AtomicBool::new(false);
static QUITTING: AtomicBool = AtomicBool::new(false);

const SHORTCUT: &str = "CommandOrControl+Alt+Shift+F12";
const LOCK_REQUEST_EVENT: &str = "lock-requested";
static HOTKEY_STATUS: Mutex<Option<ShortcutStatus>> = Mutex::new(None);

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ShortcutStatus {
    shortcut: String,
    label: String,
    registered: bool,
}

pub(crate) fn is_locked() -> bool {
    LOCKED.load(Ordering::SeqCst)
}

fn shortcut_label() -> String {
    if cfg!(target_os = "macos") {
        "⌘ + ⌥ + Shift + F12".into()
    } else {
        "Ctrl + Alt + Shift + F12".into()
    }
}

fn restore_window(window: &WebviewWindow) {
    let _ = window.set_always_on_top(false);
    let _ = window.set_fullscreen(false);
    let _ = window.set_focus();
}

fn show_main_window(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let _ = window.show();
    let _ = window.unminimize();
    let _ = window.set_focus();
}

/// Chiede al frontend di avviare il blocco con la combinazione salvata.
/// Il backend non conosce la combinazione: vive solo nel frontend.
pub(crate) fn request_lock(app: &AppHandle, source: &'static str) {
    if LOCKED.load(Ordering::SeqCst) {
        return;
    }
    // Il flag copre il caso in cui il frontend non sia ancora pronto a ricevere l'evento.
    LOCK_REQUESTED.store(true, Ordering::SeqCst);
    show_main_window(app);
    let _ = app.emit(LOCK_REQUEST_EVENT, source);
}

#[tauri::command]
fn take_lock_request() -> bool {
    LOCK_REQUESTED.swap(false, Ordering::SeqCst) && !LOCKED.load(Ordering::SeqCst)
}

/// Chiamata dal thread di guardia quando gli hook sono stati rimossi.
pub(crate) fn release_lock(app: &AppHandle, window: &WebviewWindow, reason: &'static str) {
    restore_window(window);
    LOCKED.store(false, Ordering::SeqCst);
    detect::reset_activity();
    // Il microfono non deve restare acceso dopo lo sblocco.
    let _ = sound::set_enabled(false);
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
    LOCK_REQUESTED.store(false, Ordering::SeqCst);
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

    detect::reset_activity();
    match guard::start(chord, app.clone(), window.clone()) {
        Ok(()) => {
            LOCK_REQUESTED.store(false, Ordering::SeqCst);
            Ok(())
        }
        Err(err) => {
            restore_window(&window);
            LOCKED.store(false, Ordering::SeqCst);
            detect::reset_activity();
            Err(err)
        }
    }
}

#[tauri::command]
fn get_autostart(app: AppHandle) -> Result<bool, String> {
    app.autolaunch()
        .is_enabled()
        .map_err(|err| format!("Impossibile leggere l'avvio automatico: {err}"))
}

#[tauri::command]
fn set_autostart(enabled: bool, app: AppHandle) -> Result<(), String> {
    let manager = app.autolaunch();
    let result = if enabled {
        manager.enable()
    } else {
        manager.disable()
    };
    result.map_err(|err| format!("Impossibile aggiornare l'avvio automatico: {err}"))
}

#[tauri::command]
async fn get_shortcut_status() -> ShortcutStatus {
    for _ in 0..40 {
        if let Ok(slot) = HOTKEY_STATUS.lock()
            && let Some(status) = slot.clone()
        {
            return status;
        }
        let _ =
            tauri::async_runtime::spawn_blocking(|| std::thread::sleep(Duration::from_millis(25)))
                .await;
    }
    ShortcutStatus {
        shortcut: SHORTCUT.into(),
        label: shortcut_label(),
        registered: false,
    }
}

#[tauri::command]
fn set_smash_detection(enabled: bool) -> Result<(), String> {
    detect::set_enabled(enabled)
}

#[tauri::command]
async fn set_sound_reaction(enabled: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || sound::set_enabled(enabled))
        .await
        .map_err(|err| format!("Impossibile impostare la reazione ai suoni: {err}"))?
}

/// La registrazione della scorciatoia globale dispatcha al thread principale e
/// attende: per non bloccare l'avvio parte da un thread separato.
fn register_shortcut_async(app: AppHandle) {
    let spawned = std::thread::Builder::new()
        .name("nene-shortcut".into())
        .spawn(move || {
            let registered = app.global_shortcut().register(SHORTCUT).is_ok();
            if !registered {
                eprintln!("Nene Busy: scorciatoia globale {SHORTCUT} non disponibile.");
            }
            if let Ok(mut slot) = HOTKEY_STATUS.lock() {
                *slot = Some(ShortcutStatus {
                    shortcut: SHORTCUT.into(),
                    label: shortcut_label(),
                    registered,
                });
            }
        });
    if let Err(err) = spawned {
        eprintln!("Nene Busy: thread scorciatoia non avviato: {err}");
    }
}

fn quit_app(app: &AppHandle) {
    if LOCKED.load(Ordering::SeqCst) {
        return;
    }
    QUITTING.store(true, Ordering::SeqCst);
    app.exit(0);
}

fn build_tray(app: &tauri::App) -> tauri::Result<()> {
    let lock_item = MenuItem::with_id(app, "tray-lock", "Blocca ora", true, None::<&str>)?;
    let show_item = MenuItem::with_id(app, "tray-show", "Mostra Nene Busy", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, "tray-quit", "Esci", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&lock_item, &show_item, &separator, &quit_item])?;

    let mut builder = TrayIconBuilder::with_id("nene-tray")
        .tooltip("Nene Busy")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "tray-lock" => request_lock(app, "tray"),
            "tray-show" => show_main_window(app),
            "tray-quit" => quit_app(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                if is_locked() {
                    show_main_window(app);
                } else {
                    request_lock(app, "tray");
                }
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    detect::initialize(app.handle());
    sound::initialize(app.handle());

    let main_window = app
        .get_webview_window("main")
        .ok_or("Finestra principale non trovata.")?;
    let window_for_close = main_window.clone();
    main_window.on_window_event(move |event| {
        if let tauri::WindowEvent::CloseRequested { api, .. } = event
            && !QUITTING.load(Ordering::SeqCst)
        {
            api.prevent_close();
            let _ = window_for_close.hide();
        }
    });

    // Con --hidden (avvio automatico) l'app parte nel tray senza mostrare la finestra.
    let hidden = std::env::args().any(|arg| arg == "--hidden");
    if !hidden {
        show_main_window(app.handle());
    }

    build_tray(app)?;
    register_shortcut_async(app.handle().clone());
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(target_os = "windows")]
    touchpad::recover();
    let app = tauri::Builder::default()
        // Senza questo, tao registra i Raw Input e Windows smette di consegnare
        // gli eventi WH_KEYBOARD_LL quando la nostra WebView2 ha il focus.
        .device_event_filter(tauri::DeviceEventFilter::Always)
        // Il single instance deve essere il primo plugin registrato.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if !is_locked() {
                show_main_window(app);
            }
        }))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .app_name("Nene Busy")
                .args(["--hidden"])
                .build(),
        )
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        request_lock(app, "shortcut");
                    }
                })
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            lock_screen,
            take_lock_request,
            open_release_page,
            get_autostart,
            set_autostart,
            get_shortcut_status,
            set_smash_detection,
            set_sound_reaction
        ])
        .setup(setup)
        .build(tauri::generate_context!())
        .expect("errore nell'avvio di Nene Busy");

    app.run(|app_handle, event| {
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Reopen { .. } = event
            && !is_locked()
        {
            // Click sull'icona nel Dock mentre la finestra e' nascosta nel tray.
            show_main_window(app_handle);
        }
        #[cfg(not(target_os = "macos"))]
        let _ = (app_handle, event);
    });
}
