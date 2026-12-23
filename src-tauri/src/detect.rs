//! Rilevamento beta e conservativo di una "manata" sulla tastiera.
//!
//! Quando l'utente lo attiva (di default e' spento) un ascoltatore passivo
//! osserva i tasti senza bloccarli. Se riconosce una raffica molto rapida di
//! tasti diversi, oppure molte dita premute insieme, chiede il blocco.
//!
//! Le soglie sono volutamente prudenti per evitare falsi positivi durante la
//! normale digitazione; per questo la funzione e' dichiarata beta.

use std::collections::{HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::AppHandle;

/// Una raffica di almeno 8 tasti diversi in 600 ms (circa 13 tasti al secondo).
const BURST_WINDOW: Duration = Duration::from_millis(600);
const BURST_PRESSES: usize = 8;
const BURST_DISTINCT: usize = 5;
/// Oppure 6 tasti distinti tenuti premuti contemporaneamente.
const SIMULTANEOUS_KEYS: usize = 6;
/// Dopo un rilevamento non ne segue un altro per un po'.
const COOLDOWN: Duration = Duration::from_secs(8);

static ENABLED: AtomicBool = AtomicBool::new(false);
static APP: OnceLock<AppHandle> = OnceLock::new();
static DETECTOR: Mutex<SmashDetector> = Mutex::new(SmashDetector::new());
static LIFECYCLE: Mutex<()> = Mutex::new(());

#[derive(Default)]
struct SmashDetector {
    enabled: bool,
    keys_down: Vec<u16>,
    presses: VecDeque<(Instant, u16)>,
    last_trigger: Option<Instant>,
}

impl SmashDetector {
    const fn new() -> Self {
        Self {
            enabled: false,
            keys_down: Vec::new(),
            presses: VecDeque::new(),
            last_trigger: None,
        }
    }

    fn reset(&mut self) {
        self.keys_down.clear();
        self.presses.clear();
        self.last_trigger = None;
    }

    fn key_down(&mut self, vk: u16, now: Instant) -> bool {
        if !self.enabled || self.keys_down.contains(&vk) {
            // Tasto gia' premuto: e' un auto-repeat, non una nuova pressione.
            return false;
        }
        self.keys_down.push(vk);
        if self.emergency_modifiers_held() {
            // Ctrl+Alt+Shift insieme fanno parte della combinazione di uscita:
            // non vogliamo bloccare lo schermo mentre si prova a sbloccarlo.
            self.presses.clear();
            return false;
        }
        while let Some((at, _)) = self.presses.front() {
            if now.saturating_duration_since(*at) > BURST_WINDOW {
                self.presses.pop_front();
            } else {
                break;
            }
        }
        self.presses.push_back((now, vk));

        let distinct: HashSet<u16> = self.presses.iter().map(|(_, key)| *key).collect();
        let burst = self.presses.len() >= BURST_PRESSES && distinct.len() >= BURST_DISTINCT;
        let simultaneous = self.keys_down.len() >= SIMULTANEOUS_KEYS;
        if !burst && !simultaneous {
            return false;
        }
        if let Some(last) = self.last_trigger
            && now.saturating_duration_since(last) < COOLDOWN
        {
            return false;
        }
        self.last_trigger = Some(now);
        self.presses.clear();
        true
    }

    fn key_up(&mut self, vk: u16) {
        self.keys_down.retain(|&key| key != vk);
    }

    fn emergency_modifiers_held(&self) -> bool {
        let mut families = [false; 3];
        for &vk in &self.keys_down {
            if let Some(family) = modifier_family(vk) {
                families[family] = true;
            }
        }
        families.into_iter().all(|held| held)
    }
}

fn modifier_family(vk: u16) -> Option<usize> {
    match vk {
        0x10 | 0xA0 | 0xA1 => Some(0),
        0x11 | 0xA2 | 0xA3 => Some(1),
        0x12 | 0xA4 | 0xA5 => Some(2),
        _ => None,
    }
}

/// Registra l'handle dell'app, usato per chiedere il blocco al frontend.
pub fn initialize(app: &AppHandle) {
    let _ = APP.set(app.clone());
}

/// Accende o spegne l'ascoltatore passivo. Il chiamante serializza le chiamate.
pub fn set_enabled(enabled: bool) -> Result<(), String> {
    let _guard = LIFECYCLE
        .lock()
        .map_err(|_| "Stato del rilevamento non disponibile.".to_string())?;
    if enabled == ENABLED.load(Ordering::SeqCst) {
        return Ok(());
    }
    if enabled {
        if APP.get().is_none() {
            return Err("Rilevamento non pronto: riavvia Nene Busy.".into());
        }
        {
            let mut detector = DETECTOR
                .lock()
                .map_err(|_| "Stato del rilevamento non disponibile.".to_string())?;
            detector.reset();
            detector.enabled = true;
        }
        ENABLED.store(true, Ordering::SeqCst);
        if let Err(err) = platform::start() {
            ENABLED.store(false, Ordering::SeqCst);
            if let Ok(mut detector) = DETECTOR.lock() {
                detector.enabled = false;
                detector.reset();
            }
            return Err(err);
        }
    } else {
        ENABLED.store(false, Ordering::SeqCst);
        if let Ok(mut detector) = DETECTOR.lock() {
            detector.enabled = false;
            detector.reset();
        }
        platform::stop();
    }
    Ok(())
}

/// Dimentica i tasti premuti senza toccare le impostazioni. Va chiamata quando
/// il blocco parte o finisce, perche' durante il blocco gli eventi non
/// arrivano piu' all'ascoltatore.
pub fn reset_activity() {
    if let Ok(mut detector) = DETECTOR.lock() {
        detector.keys_down.clear();
        detector.presses.clear();
    }
}

fn report_key_down(vk: u16) {
    if !ENABLED.load(Ordering::SeqCst) || crate::is_locked() {
        return;
    }
    let triggered = DETECTOR
        .lock()
        .map(|mut detector| detector.key_down(vk, Instant::now()))
        .unwrap_or(false);
    if triggered && let Some(app) = APP.get() {
        crate::request_lock(app, "smash");
    }
}

fn report_key_up(vk: u16) {
    if let Ok(mut detector) = DETECTOR.lock() {
        detector.key_up(vk);
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use super::{report_key_down, report_key_up};
    use std::ffi::c_void;
    use std::sync::Mutex;
    use std::sync::mpsc;
    use std::time::Duration;
    use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, GetMessageW, HC_ACTION, KBDLLHOOKSTRUCT, MSG,
        PostThreadMessageW, SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx,
        WH_KEYBOARD_LL, WM_APP, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
    };

    const WM_APP_DETECT_QUIT: u32 = WM_APP + 2;

    static WORKER: Mutex<Option<Worker>> = Mutex::new(None);

    struct Worker {
        thread_id: u32,
        handle: std::thread::JoinHandle<()>,
    }

    struct Hook(*mut c_void);

    unsafe impl Send for Hook {}

    impl Drop for Hook {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    UnhookWindowsHookEx(self.0);
                }
            }
        }
    }

    pub(super) fn start() -> Result<(), String> {
        let (ready_tx, ready_rx) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("nene-smash-detect".into())
            .spawn(move || hook_thread(ready_tx));
        let handle = match spawned {
            Ok(handle) => handle,
            Err(err) => return Err(format!("Impossibile avviare il rilevamento: {err}")),
        };

        match ready_rx.recv_timeout(Duration::from_secs(3)) {
            Ok(Ok(thread_id)) => {
                if let Ok(mut worker) = WORKER.lock() {
                    *worker = Some(Worker { thread_id, handle });
                }
                Ok(())
            }
            Ok(Err(err)) => {
                let _ = handle.join();
                Err(err)
            }
            Err(_) => {
                let _ = handle.join();
                Err("Tempo scaduto durante l'attivazione del rilevamento.".into())
            }
        }
    }

    pub(super) fn stop() {
        let worker = WORKER.lock().ok().and_then(|mut slot| slot.take());
        if let Some(worker) = worker {
            unsafe {
                PostThreadMessageW(worker.thread_id, WM_APP_DETECT_QUIT, 0, 0);
            }
            let _ = worker.handle.join();
        }
    }

    fn hook_thread(ready: mpsc::Sender<Result<u32, String>>) {
        let module = unsafe { GetModuleHandleW(std::ptr::null()) };
        let hook = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_hook), module, 0) };
        if hook.is_null() {
            let _ = ready.send(Err(
                "Impossibile installare l'ascolto della tastiera per il rilevamento.".into(),
            ));
            return;
        }
        let _hook = Hook(hook);
        let thread_id = unsafe { GetCurrentThreadId() };
        if ready.send(Ok(thread_id)).is_err() {
            return;
        }

        let mut message = MSG::default();
        loop {
            let result = unsafe { GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) };
            if result <= 0 || message.message == WM_APP_DETECT_QUIT {
                break;
            }
            unsafe {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
        // `_hook` viene rimosso qui dal Drop, prima di uscire dal thread.
    }

    unsafe extern "system" fn keyboard_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= HC_ACTION as i32 && lparam != 0 {
            let info = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
            let message = wparam as u32;
            let Ok(vk) = u16::try_from(info.vkCode) else {
                return unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) };
            };
            if message == WM_KEYDOWN || message == WM_SYSKEYDOWN {
                report_key_down(vk);
            } else if message == WM_KEYUP || message == WM_SYSKEYUP {
                report_key_up(vk);
            }
        }
        // L'ascolto e' passivo: i tasti arrivano normalmente alle altre app.
        unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::super::ENABLED;
    use super::{report_key_down, report_key_up};
    use crate::chord::vk_for_macos_keycode;
    use crate::guard::modifier_flag_mask;
    use core_foundation::runloop::{CFRunLoop, kCFRunLoopCommonModes, kCFRunLoopDefaultMode};
    use core_graphics::event::{
        CGEvent, CGEventTap, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement,
        CGEventType, CallbackResult, EventField,
    };
    use std::sync::atomic::Ordering;
    use std::sync::{Mutex, mpsc};
    use std::time::Duration;

    static WORKER: Mutex<Option<std::thread::JoinHandle<()>>> = Mutex::new(None);

    pub(super) fn start() -> Result<(), String> {
        crate::guard::preflight()?;
        let (ready_tx, ready_rx) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("nene-smash-detect".into())
            .spawn(move || tap_thread(ready_tx));
        let handle = match spawned {
            Ok(handle) => handle,
            Err(err) => return Err(format!("Impossibile avviare il rilevamento: {err}")),
        };

        match ready_rx.recv_timeout(Duration::from_secs(3)) {
            Ok(Ok(())) => {
                if let Ok(mut worker) = WORKER.lock() {
                    *worker = Some(handle);
                }
                Ok(())
            }
            Ok(Err(err)) => {
                let _ = handle.join();
                Err(err)
            }
            Err(_) => {
                let _ = handle.join();
                Err("Tempo scaduto durante l'attivazione del rilevamento.".into())
            }
        }
    }

    pub(super) fn stop() {
        let worker = WORKER.lock().ok().and_then(|mut slot| slot.take());
        if let Some(handle) = worker {
            let _ = handle.join();
        }
    }

    fn tap_thread(ready: mpsc::Sender<Result<(), String>>) {
        let tap = match CGEventTap::new(
            CGEventTapLocation::HID,
            CGEventTapPlacement::HeadInsertEventTap,
            CGEventTapOptions::ListenOnly,
            vec![
                CGEventType::KeyDown,
                CGEventType::KeyUp,
                CGEventType::FlagsChanged,
            ],
            |_proxy, event_type, event| {
                if matches!(
                    event_type,
                    CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput
                ) {
                    return CallbackResult::Keep;
                }
                handle_event(event_type, event);
                CallbackResult::Keep
            },
        ) {
            Ok(tap) => tap,
            Err(()) => {
                let _ = ready.send(Err(
                    "Impossibile installare l'ascolto passivo della tastiera. Controlla i permessi di Monitoraggio input e Accessibilità.".into(),
                ));
                return;
            }
        };
        let source = match tap.mach_port().create_runloop_source(0) {
            Ok(source) => source,
            Err(()) => {
                let _ = ready.send(Err(
                    "Impossibile collegare il rilevamento al run loop di sistema.".into(),
                ));
                return;
            }
        };
        let run_loop = CFRunLoop::get_current();
        run_loop.add_source(&source, unsafe { kCFRunLoopCommonModes });
        tap.enable();
        if ready.send(Ok(())).is_err() {
            return;
        }

        while ENABLED.load(Ordering::SeqCst) {
            CFRunLoop::run_in_mode(
                unsafe { kCFRunLoopDefaultMode },
                Duration::from_millis(150),
                false,
            );
        }

        run_loop.remove_source(&source, unsafe { kCFRunLoopCommonModes });
        drop(source);
        drop(tap);
    }

    fn handle_event(event_type: CGEventType, event: &CGEvent) {
        let raw_keycode = event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE);
        let Ok(keycode) = u16::try_from(raw_keycode) else {
            return;
        };
        let Some(vk) = vk_for_macos_keycode(keycode) else {
            return;
        };
        match event_type {
            CGEventType::KeyDown => {
                if event.get_integer_value_field(EventField::KEYBOARD_EVENT_AUTOREPEAT) != 0 {
                    return;
                }
                report_key_down(vk);
            }
            CGEventType::KeyUp => report_key_up(vk),
            CGEventType::FlagsChanged => {
                let Some(mask) = modifier_flag_mask(vk) else {
                    return;
                };
                let flag_down = event.get_flags().bits() & mask != 0;
                let already_down = super::DETECTOR
                    .lock()
                    .map(|detector| detector.keys_down.contains(&vk))
                    .unwrap_or(false);
                if flag_down && !already_down {
                    report_key_down(vk);
                } else {
                    report_key_up(vk);
                }
            }
            _ => {}
        }
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use super::super::ENABLED;
    use super::{report_key_down, report_key_up};
    use crate::chord::vk_for_linux_keysym;
    use std::ffi::{c_char, c_int, c_ulong};
    use std::slice;
    use std::sync::atomic::Ordering;
    use std::sync::{Mutex, OnceLock, mpsc};
    use std::time::Duration;
    use x11_dl::xlib::{self, Display, Xlib};
    use x11_dl::xrecord::{XRecordInterceptData, XRecordRange, XRecordRange8, Xf86vmode};

    static WORKER: Mutex<Option<std::thread::JoinHandle<()>>> = Mutex::new(None);
    static FUNCTIONS: OnceLock<X11Functions> = OnceLock::new();

    #[derive(Clone, Copy)]
    struct X11Functions {
        keycode_to_keysym: unsafe extern "C" fn(*mut Display, u8, c_int, c_int) -> c_ulong,
        free_data: unsafe extern "C" fn(*mut XRecordInterceptData),
    }

    pub(super) fn start() -> Result<(), String> {
        crate::guard::preflight()?;
        let (ready_tx, ready_rx) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("nene-smash-detect".into())
            .spawn(move || record_thread(ready_tx));
        let handle = match spawned {
            Ok(handle) => handle,
            Err(err) => return Err(format!("Impossibile avviare il rilevamento: {err}")),
        };

        match ready_rx.recv_timeout(Duration::from_secs(3)) {
            Ok(Ok(())) => {
                if let Ok(mut worker) = WORKER.lock() {
                    *worker = Some(handle);
                }
                Ok(())
            }
            Ok(Err(err)) => {
                let _ = handle.join();
                Err(err)
            }
            Err(_) => {
                let _ = handle.join();
                Err("Tempo scaduto durante l'attivazione del rilevamento.".into())
            }
        }
    }

    pub(super) fn stop() {
        let worker = WORKER.lock().ok().and_then(|mut slot| slot.take());
        if let Some(handle) = worker {
            let _ = handle.join();
        }
    }

    fn record_thread(ready: mpsc::Sender<Result<(), String>>) {
        let xlib = match Xlib::open() {
            Ok(xlib) => xlib,
            Err(err) => {
                let _ = ready.send(Err(format!("Impossibile caricare libX11: {err}")));
                return;
            }
        };
        let xtst = match Xf86vmode::open() {
            Ok(xtst) => xtst,
            Err(err) => {
                let _ = ready.send(Err(format!(
                    "Impossibile caricare libXtst, necessaria per il rilevamento: {err}"
                )));
                return;
            }
        };
        let control = unsafe { (xlib.XOpenDisplay)(std::ptr::null()) };
        if control.is_null() {
            let _ = ready.send(Err("Impossibile collegarsi al server X11.".into()));
            return;
        }
        let data = unsafe { (xlib.XOpenDisplay)(std::ptr::null()) };
        if data.is_null() {
            unsafe {
                (xlib.XCloseDisplay)(control);
            }
            let _ = ready.send(Err("Impossibile collegarsi al server X11.".into()));
            return;
        }

        let mut major = 0;
        let mut minor = 0;
        if unsafe { (xtst.XRecordQueryVersion)(control, &mut major, &mut minor) } == 0 {
            unsafe {
                (xlib.XCloseDisplay)(data);
                (xlib.XCloseDisplay)(control);
            }
            let _ = ready.send(Err(
                "L'estensione XRecord non e' disponibile su questo server X11.".into(),
            ));
            return;
        }

        let range = unsafe { (xtst.XRecordAllocRange)() };
        if range.is_null() {
            unsafe {
                (xlib.XCloseDisplay)(data);
                (xlib.XCloseDisplay)(control);
            }
            let _ = ready.send(Err(
                "Impossibile preparare l'ascolto degli eventi tastiera.".into(),
            ));
            return;
        }
        unsafe {
            (*range).device_events = XRecordRange8 {
                first: xlib::KeyPress as u8,
                last: xlib::KeyRelease as u8,
            };
        }

        let mut range_list: [*mut XRecordRange; 1] = [range];
        let mut root = unsafe { (xlib.XDefaultRootWindow)(control) };
        let context = unsafe {
            (xtst.XRecordCreateContext)(control, 0, &mut root, 1, range_list.as_mut_ptr(), 1)
        };
        if context == 0 {
            unsafe {
                (xlib.XFree)(range.cast());
                (xlib.XCloseDisplay)(data);
                (xlib.XCloseDisplay)(control);
            }
            let _ = ready.send(Err(
                "Impossibile creare il contesto di ascolto XRecord.".into()
            ));
            return;
        }
        unsafe {
            (xlib.XSync)(control, 0);
        }

        let _ = FUNCTIONS.set(X11Functions {
            keycode_to_keysym: xlib.XkbKeycodeToKeysym,
            free_data: xtst.XRecordFreeData,
        });
        let enabled = unsafe {
            (xtst.XRecordEnableContextAsync)(
                data,
                context,
                Some(record_callback),
                data.cast::<c_char>(),
            )
        };
        if enabled == 0 {
            unsafe {
                (xtst.XRecordFreeContext)(control, context);
                (xlib.XFree)(range.cast());
                (xlib.XCloseDisplay)(data);
                (xlib.XCloseDisplay)(control);
            }
            let _ = ready.send(Err(
                "Impossibile avviare l'ascolto XRecord degli eventi tastiera.".into(),
            ));
            return;
        }
        if ready.send(Ok(())).is_err() {
            unsafe {
                (xtst.XRecordDisableContext)(control, context);
                (xtst.XRecordFreeContext)(control, context);
                (xlib.XFree)(range.cast());
                (xlib.XCloseDisplay)(data);
                (xlib.XCloseDisplay)(control);
            }
            return;
        }

        while ENABLED.load(Ordering::SeqCst) {
            unsafe {
                (xtst.XRecordProcessReplies)(data);
            }
            std::thread::sleep(Duration::from_millis(8));
        }

        unsafe {
            (xtst.XRecordDisableContext)(control, context);
            (xlib.XSync)(control, 0);
            (xtst.XRecordFreeContext)(control, context);
            (xlib.XFree)(range.cast());
            (xlib.XCloseDisplay)(data);
            (xlib.XCloseDisplay)(control);
        }
    }

    unsafe extern "C" fn record_callback(
        client_data: *mut c_char,
        intercept: *mut XRecordInterceptData,
    ) {
        if intercept.is_null() {
            return;
        }
        let Some(functions) = FUNCTIONS.get() else {
            return;
        };
        let record = unsafe { &*intercept };
        if record.category == x11_dl::xrecord::XRecordFromServer
            && record.data_len >= 2
            && !record.data.is_null()
        {
            let bytes = unsafe { slice::from_raw_parts(record.data, record.data_len as usize) };
            let kind = i32::from(bytes[0] & 0x7f);
            let keycode = bytes[1];
            if kind == xlib::KeyPress || kind == xlib::KeyRelease {
                let keysym = unsafe {
                    (functions.keycode_to_keysym)(client_data.cast::<Display>(), keycode, 0, 0)
                } as u32;
                if let Some(vk) = vk_for_linux_keysym(keysym) {
                    if kind == xlib::KeyPress {
                        report_key_down(vk);
                    } else {
                        report_key_up(vk);
                    }
                }
            }
        }
        unsafe {
            (functions.free_data)(intercept);
        }
    }
}

#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
mod platform {
    pub(super) fn start() -> Result<(), String> {
        Err("Il rilevamento automatico è disponibile solo su Windows, macOS e Linux.".into())
    }

    pub(super) fn stop() {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> (SmashDetector, Instant) {
        let mut detector = SmashDetector::new();
        detector.enabled = true;
        (detector, Instant::now())
    }

    #[test]
    fn normal_typing_does_not_trigger() {
        let (mut detector, _) = base();
        let start = Instant::now();
        for index in 0..20u64 {
            let key = 0x41 + (index % 20) as u16;
            let at = start + Duration::from_millis(index * 150);
            assert!(!detector.key_down(key, at));
            detector.key_up(key);
        }
    }

    #[test]
    fn repeated_single_key_does_not_trigger() {
        let (mut detector, _) = base();
        let start = Instant::now();
        for index in 0..40u64 {
            let at = start + Duration::from_millis(index * 30);
            assert!(!detector.key_down(0x20, at));
        }
    }

    #[test]
    fn fast_burst_triggers_once() {
        let (mut detector, start) = base();
        let mut fired = false;
        for index in 0..8u16 {
            let at = start + Duration::from_millis(u64::from(index) * 50);
            fired |= detector.key_down(0x41 + index, at);
        }
        assert!(fired);
        assert!(!detector.key_down(0x5A, start + Duration::from_millis(500)));
        assert!(!detector.key_down(0x5B, start + Duration::from_millis(550)));
    }

    #[test]
    fn many_keys_held_together_trigger() {
        let (mut detector, start) = base();
        let mut fired = false;
        for index in 0..6u16 {
            fired |= detector.key_down(0x41 + index, start + Duration::from_millis(10));
        }
        assert!(fired);
    }

    #[test]
    fn emergency_modifiers_suppress_burst() {
        let (mut detector, start) = base();
        for (index, key) in [0xA2u16, 0xA4, 0xA0].into_iter().enumerate() {
            assert!(!detector.key_down(key, start + Duration::from_millis(index as u64 * 10)));
        }
        let mut fired = false;
        for index in 0..10u16 {
            fired |= detector.key_down(
                0x41 + index,
                start + Duration::from_millis(100 + u64::from(index) * 30),
            );
        }
        assert!(!fired);
    }

    #[test]
    fn disabled_detector_ignores_keys() {
        let (mut detector, start) = base();
        detector.enabled = false;
        for index in 0..10u16 {
            assert!(!detector.key_down(0x41 + index, start + Duration::from_millis(10)));
        }
    }
}
