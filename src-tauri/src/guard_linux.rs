//! Blocco globale di tastiera e mouse tramite grab X11 (Linux, solo Xorg).
//!
//! Il thread `nene-guard` apre una connessione X11 dedicata, cattura tastiera e
//! puntatore sul root window e fa girare il ciclo eventi: ogni tasto, click e
//! rotellina viene inghiottito e accodato, mentre i movimenti passano come su
//! Windows/macOS (il cursore viene solo confinato nello schermo bloccato). Un
//! secondo thread (`nene-input-emitter`) svuota la coda ogni ~16 ms e la manda
//! al frontend come evento `playground-input`.
//!
//! Su Wayland non e' possibile intercettare globalmente input e scorciatoie:
//! l'app rifiuta di partire in una sessione Wayland e chiede di usare Xorg.

use crate::chord::{Chord, ChordMatcher, vk_for_linux_keysym};
use crate::input::{
    Batch, EMIT_INTERVAL, MAX_QUEUED_EVENTS, MonitorRect, PLAYGROUND_EVENT, RawEvent,
};
use std::collections::VecDeque;
use std::ffi::c_int;
use std::mem::MaybeUninit;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock, mpsc};
use std::time::Duration;
use tauri::{AppHandle, Emitter, WebviewWindow};
use x11_dl::xlib::{self, Display, XEvent, Xlib};

static RUNNING: AtomicBool = AtomicBool::new(false);
static SHARED: OnceLock<Mutex<Shared>> = OnceLock::new();

#[derive(Default)]
struct Shared {
    matcher: ChordMatcher,
    events: VecDeque<RawEvent>,
    unlock_reason: Option<&'static str>,
}

impl Shared {
    fn push(&mut self, event: RawEvent) {
        if self.events.len() >= MAX_QUEUED_EVENTS {
            self.events.pop_front();
        }
        self.events.push_back(event);
    }
}

/// Controlla che la sessione sia Xorg/X11: su Wayland il grab globale non basta.
pub fn preflight() -> Result<(), String> {
    let session_type = std::env::var("XDG_SESSION_TYPE").unwrap_or_default();
    let has_wayland = std::env::var_os("WAYLAND_DISPLAY").is_some()
        || session_type.eq_ignore_ascii_case("wayland");
    if has_wayland {
        return Err(
            "Su Linux il blocco funziona solo in una sessione Xorg (X11): Wayland non permette a un'app di bloccare mouse, tastiera e scorciatoie di sistema. Esci dalla sessione, scegli Xorg nella schermata di accesso e riprova.".into(),
        );
    }
    if std::env::var_os("DISPLAY").is_none() {
        return Err(
            "Nessun server X11 disponibile: avvia Nene Busy dentro una sessione grafica Xorg."
                .into(),
        );
    }
    Ok(())
}

pub fn start(chord: Chord, app: AppHandle, window: WebviewWindow) -> Result<(), String> {
    if RUNNING.swap(true, Ordering::SeqCst) {
        return Err("Il blocco è già attivo.".into());
    }
    if let Err(err) = preflight() {
        RUNNING.store(false, Ordering::SeqCst);
        return Err(err);
    }

    let monitor = MonitorRect::current(&window);
    let (ready_tx, ready_rx) = mpsc::channel();
    let spawned = std::thread::Builder::new()
        .name("nene-guard".into())
        .spawn(move || run_guard(chord, app, window, monitor, ready_tx));

    if let Err(err) = spawned {
        RUNNING.store(false, Ordering::SeqCst);
        return Err(format!("Impossibile avviare il blocco: {err}"));
    }

    match ready_rx.recv_timeout(Duration::from_secs(3)) {
        Ok(Ok(())) => Ok(()),
        Ok(Err(err)) => {
            RUNNING.store(false, Ordering::SeqCst);
            Err(err)
        }
        Err(_) => {
            RUNNING.store(false, Ordering::SeqCst);
            Err("Tempo scaduto durante l'attivazione del blocco.".into())
        }
    }
}

fn run_guard(
    chord: Chord,
    app: AppHandle,
    window: WebviewWindow,
    monitor: Option<MonitorRect>,
    ready: mpsc::Sender<Result<(), String>>,
) {
    let xlib = match Xlib::open() {
        Ok(xlib) => xlib,
        Err(err) => {
            let _ = ready.send(Err(format!("Impossibile caricare libX11: {err}")));
            return;
        }
    };
    let shared = SHARED.get_or_init(|| Mutex::new(Shared::default()));
    {
        let mut state = match shared.lock() {
            Ok(state) => state,
            Err(_) => {
                RUNNING.store(false, Ordering::SeqCst);
                let _ = ready.send(Err("Stato del blocco non disponibile.".into()));
                return;
            }
        };
        state.matcher = ChordMatcher::new(&chord);
        state.events.clear();
        state.unlock_reason = None;
    }

    let display: *mut Display = unsafe { (xlib.XOpenDisplay)(std::ptr::null()) };
    if display.is_null() {
        let _ = ready.send(Err("Impossibile collegarsi al server X11.".into()));
        return;
    }
    let root = unsafe { (xlib.XDefaultRootWindow)(display) };
    let event_mask = (xlib::KeyPressMask
        | xlib::KeyReleaseMask
        | xlib::ButtonPressMask
        | xlib::ButtonReleaseMask
        | xlib::PointerMotionMask) as i32;
    unsafe {
        (xlib.XSelectInput)(display, root, event_mask as i64);
    }

    let keyboard = unsafe {
        (xlib.XGrabKeyboard)(
            display,
            root,
            0,
            xlib::GrabModeAsync,
            xlib::GrabModeAsync,
            xlib::CurrentTime,
        )
    };
    if keyboard != xlib::GrabSuccess {
        unsafe {
            (xlib.XCloseDisplay)(display);
        }
        RUNNING.store(false, Ordering::SeqCst);
        let _ = ready.send(Err(
            "Impossibile bloccare la tastiera: un altro programma la sta già catturando. Chiudilo e riprova.".into(),
        ));
        return;
    }

    let pointer_mask =
        (xlib::ButtonPressMask | xlib::ButtonReleaseMask | xlib::PointerMotionMask) as u32;
    let pointer = unsafe {
        (xlib.XGrabPointer)(
            display,
            root,
            0,
            pointer_mask,
            xlib::GrabModeAsync,
            xlib::GrabModeAsync,
            0,
            0,
            xlib::CurrentTime,
        )
    };
    if pointer != xlib::GrabSuccess {
        unsafe {
            (xlib.XUngrabKeyboard)(display, xlib::CurrentTime);
            (xlib.XCloseDisplay)(display);
        }
        RUNNING.store(false, Ordering::SeqCst);
        let _ = ready.send(Err(
            "Impossibile bloccare il mouse: un altro programma lo sta già catturando. Chiudilo e riprova.".into(),
        ));
        return;
    }

    let emit_app = app.clone();
    let emitter = match std::thread::Builder::new()
        .name("nene-input-emitter".into())
        .spawn(move || emit_loop(emit_app, monitor))
    {
        Ok(handle) => handle,
        Err(err) => {
            unsafe {
                (xlib.XUngrabPointer)(display, xlib::CurrentTime);
                (xlib.XUngrabKeyboard)(display, xlib::CurrentTime);
                (xlib.XCloseDisplay)(display);
            }
            RUNNING.store(false, Ordering::SeqCst);
            let _ = ready.send(Err(format!(
                "Impossibile avviare l'invio degli input: {err}"
            )));
            return;
        }
    };

    // Se il chiamante ha rinunciato (timeout), non restare bloccati: rilascia i grab.
    if ready.send(Ok(())).is_err() {
        RUNNING.store(false, Ordering::SeqCst);
        unsafe {
            (xlib.XUngrabPointer)(display, xlib::CurrentTime);
            (xlib.XUngrabKeyboard)(display, xlib::CurrentTime);
            (xlib.XCloseDisplay)(display);
        }
        let _ = emitter.join();
        return;
    }

    let mut unlocked = false;
    while !unlocked {
        let mut raw = MaybeUninit::<XEvent>::zeroed();
        unsafe {
            (xlib.XNextEvent)(display, raw.as_mut_ptr());
        }
        let event = unsafe { raw.assume_init() };
        let kind = unsafe { event.type_ };
        match kind {
            xlib::KeyPress | xlib::KeyRelease => {
                let key = unsafe { event.key };
                let keysym =
                    unsafe { (xlib.XkbKeycodeToKeysym)(display, key.keycode as u8, 0, 0) as u32 };
                if handle_key(kind, keysym, shared) {
                    unlocked = true;
                }
            }
            xlib::MotionNotify => {
                let motion = unsafe { event.motion };
                let (x, y) =
                    clamp_pointer(&xlib, display, root, motion.x_root, motion.y_root, monitor);
                if let Ok(mut state) = shared.lock() {
                    state.push(RawEvent::Move { x, y });
                }
            }
            xlib::ButtonPress => {
                let button = unsafe { event.button };
                let (x, y) =
                    clamp_pointer(&xlib, display, root, button.x_root, button.y_root, monitor);
                let wheel = match button.button {
                    4 => Some((120, false)),
                    5 => Some((-120, false)),
                    6 => Some((-120, true)),
                    7 => Some((120, true)),
                    _ => None,
                };
                if let Ok(mut state) = shared.lock() {
                    if let Some((delta, horizontal)) = wheel {
                        state.push(RawEvent::Wheel {
                            x,
                            y,
                            delta,
                            horizontal,
                        });
                    } else {
                        let code = match button.button {
                            1 => 0,
                            3 => 1,
                            _ => 2,
                        };
                        state.push(RawEvent::Click { x, y, button: code });
                    }
                }
            }
            _ => {}
        }
    }

    // Sblocca il prima possibile l'input: i grab vanno via prima di ogni altra cosa.
    unsafe {
        (xlib.XUngrabPointer)(display, xlib::CurrentTime);
        (xlib.XUngrabKeyboard)(display, xlib::CurrentTime);
        (xlib.XSync)(display, 0);
        (xlib.XCloseDisplay)(display);
    }
    RUNNING.store(false, Ordering::SeqCst);

    let reason = shared
        .lock()
        .ok()
        .and_then(|state| state.unlock_reason)
        .unwrap_or("shutdown");

    let _ = emitter.join();
    crate::release_lock(&app, &window, reason);
}

/// Gestisce un evento di tastiera; restituisce `true` quando la combinazione
/// di sblocco o l'uscita di emergenza e' stata premuta.
fn handle_key(kind: c_int, keysym: u32, shared: &'static Mutex<Shared>) -> bool {
    let Some(vk) = vk_for_linux_keysym(keysym) else {
        return false;
    };
    let Ok(mut state) = shared.lock() else {
        return false;
    };
    if kind == xlib::KeyPress {
        let repeat = state.matcher.is_pressed(vk);
        state.push(RawEvent::Key { vk, repeat });
        let unlocked = state.matcher.key_down(vk);
        check_unlock(&mut state, unlocked)
    } else {
        state.matcher.key_up(vk);
        false
    }
}

fn check_unlock(state: &mut Shared, unlocked: bool) -> bool {
    if unlocked && state.unlock_reason.is_none() {
        let reason = if state.matcher.chord_held() {
            "chord"
        } else {
            "emergency"
        };
        state.unlock_reason = Some(reason);
        return true;
    }
    false
}

/// Confina il cursore nello schermo bloccato, correggendo la posizione con XWarpPointer.
fn clamp_pointer(
    xlib: &Xlib,
    display: *mut Display,
    root: xlib::Window,
    x: i32,
    y: i32,
    monitor: Option<MonitorRect>,
) -> (i32, i32) {
    let Some(rect) = monitor else {
        return (x, y);
    };
    let cx = x.clamp(rect.x, rect.x + rect.width - 1);
    let cy = y.clamp(rect.y, rect.y + rect.height - 1);
    if cx != x || cy != y {
        unsafe {
            (xlib.XWarpPointer)(display, 0, root, 0, 0, 0, 0, cx, cy);
        }
    }
    (cx, cy)
}

fn emit_loop(app: AppHandle, monitor: Option<MonitorRect>) {
    let Some(rect) = monitor else {
        return;
    };
    let Some(shared) = SHARED.get() else {
        return;
    };
    while RUNNING.load(Ordering::SeqCst) {
        std::thread::sleep(EMIT_INTERVAL);
        let events: Vec<RawEvent> = shared
            .lock()
            .map(|mut state| state.events.drain(..).collect())
            .unwrap_or_default();
        if events.is_empty() {
            continue;
        }
        let batch = Batch::from_events(events, rect);
        if !batch.is_empty() {
            let _ = app.emit(PLAYGROUND_EVENT, &batch);
        }
    }
}
