//! Blocco globale di tastiera e mouse tramite low-level hook di Windows.
//!
//! Il thread `nene-guard` installa gli hook e pompa i messaggi; ogni evento
//! viene inghiottito e accodato. Un secondo thread (`nene-input-emitter`)
//! svuota la coda ogni ~16 ms e la manda al frontend come evento
//! `playground-input`, cosi' il canvas puo' reagire senza mai ricevere input
//! reale. Gli hook vengono rimossi appena viene premuta la combinazione di
//! sblocco (o l'uscita di emergenza).

use crate::chord::{Chord, ChordMatcher};
use crate::input::{
    Batch, EMIT_INTERVAL, MAX_QUEUED_EVENTS, MonitorRect, PLAYGROUND_EVENT, RawEvent,
};
use crate::touchpad;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock, mpsc};
use std::time::Duration;
use tauri::{AppHandle, Emitter, WebviewWindow};
use windows_sys::Win32::Foundation::{GetLastError, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Power::{
    ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SetThreadExecutionState,
};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, ClipCursor, DispatchMessageW, GetMessageW, HC_ACTION, KBDLLHOOKSTRUCT, MSG,
    MSLLHOOKSTRUCT, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, SetWindowsHookExW,
    TranslateMessage, UnhookWindowsHookEx, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_APP, WM_KEYDOWN,
    WM_KEYUP, WM_LBUTTONDOWN, WM_MBUTTONDOWN, WM_MOUSEHWHEEL, WM_MOUSEMOVE, WM_MOUSEWHEEL,
    WM_RBUTTONDOWN, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_XBUTTONDOWN,
};

const WM_APP_UNLOCK: u32 = WM_APP + 1;

static RUNNING: AtomicBool = AtomicBool::new(false);
static SHARED: OnceLock<Mutex<Shared>> = OnceLock::new();

#[derive(Default)]
struct Shared {
    matcher: ChordMatcher,
    events: VecDeque<RawEvent>,
    hook_thread: u32,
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

struct HookHandle(*mut core::ffi::c_void);

unsafe impl Send for HookHandle {}

impl Drop for HookHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                UnhookWindowsHookEx(self.0);
            }
        }
    }
}

pub fn preflight() -> Result<(), String> {
    Ok(())
}

pub fn start(chord: Chord, app: AppHandle, window: WebviewWindow) -> Result<(), String> {
    if RUNNING.swap(true, Ordering::SeqCst) {
        return Err("Il blocco è già attivo.".into());
    }

    let monitor = MonitorRect::current(&window);
    let (ready_tx, ready_rx) = mpsc::channel();
    let spawned = std::thread::Builder::new()
        .name("nene-guard".into())
        .spawn(move || run_hooks(chord, app, window, monitor, ready_tx));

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

fn reset_shared(chord: &Chord, thread_id: u32) -> Result<(), String> {
    let cell = SHARED.get_or_init(|| Mutex::new(Shared::default()));
    let mut state = cell
        .lock()
        .map_err(|_| "Stato del blocco non disponibile.".to_string())?;
    state.matcher = ChordMatcher::new(chord);
    state.events.clear();
    state.hook_thread = thread_id;
    state.unlock_reason = None;
    Ok(())
}

fn run_hooks(
    chord: Chord,
    app: AppHandle,
    window: WebviewWindow,
    monitor: Option<MonitorRect>,
    ready: mpsc::Sender<Result<(), String>>,
) {
    let thread_id = unsafe { GetCurrentThreadId() };
    let touchpad = touchpad::suppress();
    if let Err(err) = reset_shared(&chord, thread_id) {
        RUNNING.store(false, Ordering::SeqCst);
        let _ = ready.send(Err(err));
        return;
    }

    // Crea la coda messaggi del thread prima che gli hook possano inviargli eventi.
    let mut startup_message = MSG::default();
    unsafe {
        PeekMessageW(
            &mut startup_message,
            std::ptr::null_mut(),
            0,
            0,
            PM_NOREMOVE,
        );
    }

    let hooks = match unsafe { install_hooks() } {
        Ok(hooks) => hooks,
        Err(err) => {
            RUNNING.store(false, Ordering::SeqCst);
            let _ = ready.send(Err(err));
            return;
        }
    };
    let (keyboard_hook, mouse_hook) = hooks;

    // Tieni il cursore confinato allo schermo bloccato.
    if let Some(rect) = monitor {
        let bounds = RECT {
            left: rect.x,
            top: rect.y,
            right: rect.x + rect.width,
            bottom: rect.y + rect.height,
        };
        unsafe {
            ClipCursor(&bounds);
        }
    }

    unsafe {
        SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED);
    }

    let emit_app = app.clone();
    let emitter = match std::thread::Builder::new()
        .name("nene-input-emitter".into())
        .spawn(move || emit_loop(emit_app, monitor))
    {
        Ok(handle) => handle,
        Err(err) => {
            RUNNING.store(false, Ordering::SeqCst);
            unsafe {
                SetThreadExecutionState(ES_CONTINUOUS);
                ClipCursor(std::ptr::null());
            }
            drop(keyboard_hook);
            drop(mouse_hook);
            let _ = ready.send(Err(format!(
                "Impossibile avviare l'invio degli input: {err}"
            )));
            return;
        }
    };

    // Se il chiamante ha rinunciato (timeout), non restare bloccati: rimuovi gli hook.
    if ready.send(Ok(())).is_err() {
        RUNNING.store(false, Ordering::SeqCst);
        drop(keyboard_hook);
        drop(mouse_hook);
        unsafe {
            SetThreadExecutionState(ES_CONTINUOUS);
            ClipCursor(std::ptr::null());
        }
        let _ = emitter.join();
        return;
    }

    let mut message = MSG::default();
    loop {
        let result = unsafe { GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) };
        if result <= 0 || message.message == WM_APP_UNLOCK {
            break;
        }
        unsafe {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }

    RUNNING.store(false, Ordering::SeqCst);
    // Sblocca il prima possibile l'input: gli hook vanno via prima di ogni altra cosa.
    drop(keyboard_hook);
    drop(mouse_hook);
    drop(touchpad);
    unsafe {
        ClipCursor(std::ptr::null());
        SetThreadExecutionState(ES_CONTINUOUS);
    }

    let reason = SHARED
        .get()
        .and_then(|cell| cell.lock().ok())
        .and_then(|state| state.unlock_reason)
        .unwrap_or("shutdown");

    let _ = emitter.join();
    crate::release_lock(&app, &window, reason);
}

unsafe fn install_hooks() -> Result<(HookHandle, HookHandle), String> {
    let module = unsafe { GetModuleHandleW(std::ptr::null()) };

    let keyboard = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_hook), module, 0) };
    if keyboard.is_null() {
        let code = unsafe { GetLastError() };
        return Err(format!("Hook tastiera non installato (codice {code})."));
    }
    let keyboard = HookHandle(keyboard);

    let mouse = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), module, 0) };
    if mouse.is_null() {
        let code = unsafe { GetLastError() };
        return Err(format!("Hook mouse non installato (codice {code})."));
    }

    Ok((keyboard, HookHandle(mouse)))
}

unsafe extern "system" fn keyboard_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= HC_ACTION as i32 && lparam != 0 {
        if let Some(cell) = SHARED.get()
            && let Ok(mut state) = cell.lock()
        {
            let info = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
            let message = wparam as u32;
            let is_down = message == WM_KEYDOWN || message == WM_SYSKEYDOWN;
            let is_up = message == WM_KEYUP || message == WM_SYSKEYUP;

            if let Ok(vk) = u16::try_from(info.vkCode) {
                if is_down {
                    let repeat = state.matcher.is_pressed(vk);
                    state.push(RawEvent::Key { vk, repeat });
                    let unlocked = state.matcher.key_down(vk);
                    if unlocked && state.unlock_reason.is_none() {
                        let reason = if state.matcher.chord_held() {
                            "chord"
                        } else {
                            "emergency"
                        };
                        state.unlock_reason = Some(reason);
                        let thread_id = state.hook_thread;
                        unsafe {
                            PostThreadMessageW(thread_id, WM_APP_UNLOCK, 0, 0);
                        }
                    }
                } else if is_up {
                    state.matcher.key_up(vk);
                }
            }
        }
        // Ogni evento resta qui: ne' il sistema ne' altre app lo ricevono.
        return 1;
    }
    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
}

unsafe extern "system" fn mouse_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= HC_ACTION as i32 && lparam != 0 {
        if let Some(cell) = SHARED.get()
            && let Ok(mut state) = cell.lock()
        {
            let info = unsafe { &*(lparam as *const MSLLHOOKSTRUCT) };
            let message = wparam as u32;
            let (x, y) = (info.pt.x, info.pt.y);
            let event = match message {
                WM_MOUSEMOVE => Some(RawEvent::Move { x, y }),
                WM_LBUTTONDOWN => Some(RawEvent::Click { x, y, button: 0 }),
                WM_RBUTTONDOWN => Some(RawEvent::Click { x, y, button: 1 }),
                WM_MBUTTONDOWN => Some(RawEvent::Click { x, y, button: 2 }),
                WM_XBUTTONDOWN => Some(RawEvent::Click { x, y, button: 3 }),
                WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
                    let delta = (info.mouseData >> 16) as u16 as i16 as i32;
                    Some(RawEvent::Wheel {
                        x,
                        y,
                        delta,
                        horizontal: message == WM_MOUSEHWHEEL,
                    })
                }
                _ => None,
            };
            if let Some(event) = event {
                state.push(event);
            }
        }
        if (wparam as u32) == WM_MOUSEMOVE {
            // Il movimento del cursore deve arrivare a Windows: senza di esso la
            // posizione resta congelata e non possiamo sapere dove sta andando.
            // Bottoni e rotellina restano invece inghiottiti qui sotto.
            return unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) };
        }
        return 1;
    }
    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
}

fn emit_loop(app: AppHandle, monitor: Option<MonitorRect>) {
    let Some(rect) = monitor else {
        return;
    };
    while RUNNING.load(Ordering::SeqCst) {
        std::thread::sleep(EMIT_INTERVAL);
        let events: Vec<RawEvent> = SHARED
            .get()
            .and_then(|cell| cell.lock().ok())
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
