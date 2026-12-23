//! Blocco globale di tastiera e mouse tramite `CGEventTap` (macOS).
//!
//! Il thread `nene-guard` installa un event tap a livello HID e fa girare il
//! suo run loop; ogni evento viene inghiottito e accodato (i movimenti del
//! cursore passano, come su Windows, per lasciare il puntatore 1:1). Un
//! secondo thread (`nene-input-emitter`) svuota la coda ogni ~16 ms e la manda
//! al frontend come evento `playground-input`. Il tap viene rimosso appena
//! viene premuta la combinazione di sblocco (o l'uscita di emergenza).
//!
//! Servono i permessi macOS di Accessibilità e Monitoraggio input: senza, il
//! sistema non consegna i tasti al tap e non permette di sopprimerli.

use crate::chord::{Chord, ChordMatcher, macos_keycode_for_vk, vk_for_macos_keycode};
use crate::input::{
    Batch, EMIT_INTERVAL, MAX_QUEUED_EVENTS, MonitorRect, PLAYGROUND_EVENT, RawEvent,
};
use core_foundation::base::TCFType;
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::CFDictionary;
use core_foundation::runloop::{CFRunLoop, kCFRunLoopCommonModes};
use core_foundation::string::CFString;
use core_graphics::display::CGDisplay;
use core_graphics::event::{
    CGEvent, CGEventFlags, CGEventTap, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement,
    CGEventType, CallbackResult, EventField,
};
use core_graphics::geometry::CGPoint;
use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, mpsc};
use std::time::Duration;
use tauri::{AppHandle, Emitter, WebviewWindow};

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> u8;
    fn AXIsProcessTrustedWithOptions(options: *const c_void) -> u8;
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGPreflightListenEventAccess() -> u8;
    fn CGRequestListenEventAccess() -> u8;
    fn CGEventTapEnable(tap: *mut c_void, enable: bool);
}

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOPMAssertionCreateWithName(
        assertion_type: *const c_void,
        assertion_level: u32,
        assertion_name: *const c_void,
        assertion_id: *mut u32,
    ) -> i32;
    fn IOPMAssertionRelease(assertion_id: u32) -> i32;
}

const IOPM_ASSERTION_LEVEL_ON: u32 = 255;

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

/// Controlla (e se serve chiede) i permessi macOS necessari al blocco.
pub fn preflight() -> Result<(), String> {
    let trusted = unsafe { AXIsProcessTrusted() != 0 };
    let listening = unsafe { CGPreflightListenEventAccess() != 0 };
    if trusted && listening {
        return Ok(());
    }

    if !trusted {
        prompt_accessibility();
    }
    if !listening {
        unsafe {
            CGRequestListenEventAccess();
        }
    }

    let mut missing = Vec::new();
    if !trusted {
        missing.push("Accessibilità");
    }
    if !listening {
        missing.push("Monitoraggio input");
    }
    Err(format!(
        "Permessi macOS mancanti: {}. Apri Impostazioni di Sistema → Privacy e sicurezza, attiva Nene Busy nelle voci indicate e riprova (se non basta, riavvia l'app).",
        missing.join(" e ")
    ))
}

fn prompt_accessibility() {
    let key = CFString::new("AXTrustedCheckOptionPrompt");
    let options = CFDictionary::from_CFType_pairs(&[(key, CFBoolean::true_value())]);
    unsafe {
        AXIsProcessTrustedWithOptions(options.as_concrete_TypeRef() as *const c_void);
    }
}

/// Evita che lo schermo vada in stop per inattività durante il gioco.
struct DisplayAssertion(u32);

impl DisplayAssertion {
    fn acquire() -> Option<Self> {
        let kind = CFString::new("PreventUserIdleDisplaySleep");
        let name = CFString::new("Nene Busy gioco attivo");
        let mut id = 0u32;
        let result = unsafe {
            IOPMAssertionCreateWithName(
                kind.as_concrete_TypeRef() as *const c_void,
                IOPM_ASSERTION_LEVEL_ON,
                name.as_concrete_TypeRef() as *const c_void,
                &mut id,
            )
        };
        (result == 0).then_some(Self(id))
    }
}

impl Drop for DisplayAssertion {
    fn drop(&mut self) {
        unsafe {
            IOPMAssertionRelease(self.0);
        }
    }
}

pub fn start(chord: Chord, app: AppHandle, window: WebviewWindow) -> Result<(), String> {
    if RUNNING.swap(true, Ordering::SeqCst) {
        return Err("Il blocco è già attivo.".into());
    }
    if chord
        .keys()
        .iter()
        .any(|&vk| macos_keycode_for_vk(vk).is_none())
    {
        RUNNING.store(false, Ordering::SeqCst);
        return Err(
            "Questa combinazione usa un tasto non disponibile su macOS. Scegline un'altra.".into(),
        );
    }
    if let Err(err) = preflight() {
        RUNNING.store(false, Ordering::SeqCst);
        return Err(err);
    }

    let monitor = current_monitor_points(&window);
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

/// Coordinate CGEvent in punti (non pixel fisici): Tauri restituisce il monitor
/// in pixel fisici, quindi qui si divide per il fattore di scala.
fn current_monitor_points(window: &WebviewWindow) -> Option<MonitorRect> {
    let monitor = window.current_monitor().ok().flatten()?;
    let scale = monitor.scale_factor();
    let position = monitor.position();
    let size = monitor.size();
    Some(MonitorRect::new(
        (position.x as f64 / scale).round() as i32,
        (position.y as f64 / scale).round() as i32,
        (size.width as f64 / scale).round() as i32,
        (size.height as f64 / scale).round() as i32,
    ))
}

fn run_guard(
    chord: Chord,
    app: AppHandle,
    window: WebviewWindow,
    monitor: Option<MonitorRect>,
    ready: mpsc::Sender<Result<(), String>>,
) {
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

    let tap_port = Arc::new(AtomicUsize::new(0));
    let tap_port_for_callback = Arc::clone(&tap_port);
    let tap = match CGEventTap::new(
        CGEventTapLocation::HID,
        CGEventTapPlacement::HeadInsertEventTap,
        CGEventTapOptions::Default,
        vec![
            CGEventType::KeyDown,
            CGEventType::KeyUp,
            CGEventType::FlagsChanged,
            CGEventType::LeftMouseDown,
            CGEventType::LeftMouseUp,
            CGEventType::RightMouseDown,
            CGEventType::RightMouseUp,
            CGEventType::OtherMouseDown,
            CGEventType::OtherMouseUp,
            CGEventType::MouseMoved,
            CGEventType::LeftMouseDragged,
            CGEventType::RightMouseDragged,
            CGEventType::OtherMouseDragged,
            CGEventType::ScrollWheel,
        ],
        move |_proxy, event_type, event| {
            handle_event(event_type, event, shared, &tap_port_for_callback, monitor)
        },
    ) {
        Ok(tap) => tap,
        Err(()) => {
            RUNNING.store(false, Ordering::SeqCst);
            let _ = ready.send(Err(
                "Impossibile installare il blocco di mouse e tastiera. Controlla i permessi di Accessibilità e Monitoraggio input e riprova.".into(),
            ));
            return;
        }
    };

    let source = match tap.mach_port().create_runloop_source(0) {
        Ok(source) => source,
        Err(()) => {
            RUNNING.store(false, Ordering::SeqCst);
            let _ = ready.send(Err(
                "Impossibile collegare il blocco al run loop di sistema.".into(),
            ));
            return;
        }
    };

    tap_port.store(
        tap.mach_port().as_concrete_TypeRef() as usize,
        Ordering::SeqCst,
    );
    let run_loop = CFRunLoop::get_current();
    run_loop.add_source(&source, unsafe { kCFRunLoopCommonModes });
    tap.enable();

    let assertion = DisplayAssertion::acquire();

    let emit_app = app.clone();
    let emitter = match std::thread::Builder::new()
        .name("nene-input-emitter".into())
        .spawn(move || emit_loop(emit_app, monitor))
    {
        Ok(handle) => handle,
        Err(err) => {
            RUNNING.store(false, Ordering::SeqCst);
            let _ = ready.send(Err(format!(
                "Impossibile avviare l'invio degli input: {err}"
            )));
            drop(tap);
            run_loop.remove_source(&source, unsafe { kCFRunLoopCommonModes });
            drop(source);
            drop(assertion);
            return;
        }
    };

    // Se il chiamante ha rinunciato (timeout), non restare bloccati: rimuovi il tap.
    if ready.send(Ok(())).is_err() {
        RUNNING.store(false, Ordering::SeqCst);
        drop(tap);
        run_loop.remove_source(&source, unsafe { kCFRunLoopCommonModes });
        drop(source);
        drop(assertion);
        let _ = emitter.join();
        return;
    }

    CFRunLoop::run_current();

    // Sblocca il prima possibile l'input: il tap va via prima di ogni altra cosa.
    drop(tap);
    run_loop.remove_source(&source, unsafe { kCFRunLoopCommonModes });
    drop(source);
    RUNNING.store(false, Ordering::SeqCst);
    drop(assertion);

    let reason = shared
        .lock()
        .ok()
        .and_then(|state| state.unlock_reason)
        .unwrap_or("shutdown");

    let _ = emitter.join();
    crate::release_lock(&app, &window, reason);
}

fn handle_event(
    event_type: CGEventType,
    event: &CGEvent,
    shared: &'static Mutex<Shared>,
    tap_port: &AtomicUsize,
    monitor: Option<MonitorRect>,
) -> CallbackResult {
    match event_type {
        CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput => {
            // macOS disattiva il tap se il callback e' lento o l'utente lo chiede:
            // riattivalo subito.
            let port = tap_port.load(Ordering::SeqCst);
            if port != 0 {
                unsafe { CGEventTapEnable(port as *mut c_void, true) };
            }
            CallbackResult::Keep
        }
        CGEventType::KeyDown | CGEventType::KeyUp | CGEventType::FlagsChanged => {
            handle_key(event_type, event, shared);
            CallbackResult::Drop
        }
        CGEventType::MouseMoved
        | CGEventType::LeftMouseDragged
        | CGEventType::RightMouseDragged
        | CGEventType::OtherMouseDragged => {
            let (x, y) = clamp_pointer(event.location(), monitor);
            if let Ok(mut state) = shared.lock() {
                state.push(RawEvent::Move { x, y });
            }
            // Il movimento del cursore deve arrivare al sistema: senza di esso
            // la posizione resta congelata e non possiamo sapere dove sta andando.
            // Bottoni e rotellina restano invece inghiottiti qui sotto.
            CallbackResult::Keep
        }
        CGEventType::LeftMouseDown | CGEventType::RightMouseDown | CGEventType::OtherMouseDown => {
            let button = match event_type {
                CGEventType::LeftMouseDown => 0,
                CGEventType::RightMouseDown => 1,
                _ => 2,
            };
            let (x, y) = clamp_pointer(event.location(), monitor);
            if let Ok(mut state) = shared.lock() {
                state.push(RawEvent::Click { x, y, button });
            }
            CallbackResult::Drop
        }
        CGEventType::LeftMouseUp | CGEventType::RightMouseUp | CGEventType::OtherMouseUp => {
            CallbackResult::Drop
        }
        CGEventType::ScrollWheel => {
            let vertical =
                event.get_integer_value_field(EventField::SCROLL_WHEEL_EVENT_DELTA_AXIS_1);
            let horizontal =
                event.get_integer_value_field(EventField::SCROLL_WHEEL_EVENT_DELTA_AXIS_2);
            let (delta, is_horizontal) = if horizontal.abs() > vertical.abs() {
                (horizontal, true)
            } else {
                (vertical, false)
            };
            if delta != 0 {
                let (x, y) = clamp_pointer(event.location(), monitor);
                if let Ok(mut state) = shared.lock() {
                    state.push(RawEvent::Wheel {
                        x,
                        y,
                        // Il motore del canvas ragiona in scatti da 120 come Windows.
                        delta: (delta * 120).clamp(i32::MIN as i64, i32::MAX as i64) as i32,
                        horizontal: is_horizontal,
                    });
                }
            }
            CallbackResult::Drop
        }
        _ => CallbackResult::Drop,
    }
}

fn handle_key(event_type: CGEventType, event: &CGEvent, shared: &'static Mutex<Shared>) {
    let raw_keycode = event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE);
    let Ok(keycode) = u16::try_from(raw_keycode) else {
        return;
    };
    let Some(vk) = vk_for_macos_keycode(keycode) else {
        return;
    };
    let Ok(mut state) = shared.lock() else {
        return;
    };

    if matches!(event_type, CGEventType::FlagsChanged) {
        let Some(mask) = modifier_flag_mask(vk) else {
            return;
        };
        let flag_down = event.get_flags().bits() & mask != 0;
        let was_pressed = state.matcher.is_pressed(vk);
        // Il flag e' condiviso tra i due modificatori (es. Shift sinistro e
        // destro): se il tasto risulta gia' premuto, questo evento lo rilascia.
        if !flag_down || was_pressed {
            state.matcher.key_up(vk);
        } else {
            state.push(RawEvent::Key { vk, repeat: false });
            let unlocked = state.matcher.key_down(vk);
            check_unlock(&mut state, unlocked);
        }
        return;
    }

    if matches!(event_type, CGEventType::KeyDown) {
        let repeat = state.matcher.is_pressed(vk);
        state.push(RawEvent::Key { vk, repeat });
        let unlocked = state.matcher.key_down(vk);
        check_unlock(&mut state, unlocked);
    } else {
        state.matcher.key_up(vk);
    }
}

pub(crate) fn modifier_flag_mask(vk: u16) -> Option<u64> {
    match vk {
        0xA0 | 0xA1 => Some(CGEventFlags::CGEventFlagShift.bits()),
        0xA2 | 0xA3 => Some(CGEventFlags::CGEventFlagControl.bits()),
        0xA4 | 0xA5 => Some(CGEventFlags::CGEventFlagAlternate.bits()),
        _ => None,
    }
}

fn check_unlock(state: &mut Shared, unlocked: bool) {
    if unlocked && state.unlock_reason.is_none() {
        let reason = if state.matcher.chord_held() {
            "chord"
        } else {
            "emergency"
        };
        state.unlock_reason = Some(reason);
        CFRunLoop::get_current().stop();
    }
}

/// Confina il cursore nello schermo bloccato; CGEvent usa punti globali.
fn clamp_pointer(point: CGPoint, monitor: Option<MonitorRect>) -> (i32, i32) {
    let Some(rect) = monitor else {
        return (point.x.round() as i32, point.y.round() as i32);
    };
    let x = point
        .x
        .clamp(rect.x as f64, (rect.x + rect.width - 1) as f64);
    let y = point
        .y
        .clamp(rect.y as f64, (rect.y + rect.height - 1) as f64);
    if x != point.x || y != point.y {
        let _ = CGDisplay::warp_mouse_cursor_position(CGPoint::new(x, y));
    }
    (x.round() as i32, y.round() as i32)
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
