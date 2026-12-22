//! Spegne temporaneamente le gesture a 3 e 4 dita del precision touchpad
//! mentre lo schermo è bloccato.
//!
//! Le gesture sono gestite a monte di `WH_MOUSE_LL`, quindi l'hook non le vede.
//! Le disattiviamo scrivendo `HKCU\...\PrecisionTouchPad` e avvisando explorer
//! tramite `IImmersiveSettingsCache` (COM non documentata, stabile da Win10 a
//! Win11 25H2). L'originale viene salvato in un backup sotto `HKCU\Software\NeneBusy`
//! e ripristinato allo sblocco, oppure all'avvio successivo se il processo muore.

use std::ffi::c_void;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Com::{
    CLSCTX_LOCAL_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, KEY_WRITE, REG_DWORD,
    REG_OPTION_NON_VOLATILE, RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW,
    RegQueryValueExW, RegSetValueExW,
};
use windows_sys::core::{GUID, HRESULT};

const PTP_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\PrecisionTouchPad";
const BACKUP_KEY: &str = r"Software\NeneBusy\TouchpadBackup";
const ACTIVE_VALUE: &str = "Active";
const ABSENT: u32 = u32::MAX;

/// Nomi registry e ID `IImmersiveSettingsCache` delle gesture (Win11 22H2+).
const SETTINGS: [(&str, i32); 4] = [
    ("ThreeFingerTapEnabled", 0x0F),
    ("FourFingerTapEnabled", 0x10),
    ("ThreeFingerSlideEnabled", 0x11),
    ("FourFingerSlideEnabled", 0x12),
];

const CLSID_IMMERSIVE_SHELL: GUID = GUID::from_u128(0xc2f03a33_21f5_47fa_b4bb_156362a2f239);
const SID_SETTINGS_CACHE: GUID = GUID::from_u128(0x53660488_8855_460b_a9ab_5cfc6b5012ca);
const IID_ISERVICE_PROVIDER: GUID = GUID::from_u128(0x6d5140c1_7436_11ce_8034_00aa006009fa);
const IID_SETTINGS_CACHE: GUID = GUID::from_u128(0x4214f6fa_eb36_4e2f_9ca2_23fdc1832df7);

#[repr(C)]
struct ServiceProviderVtbl {
    _query_interface:
        unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    _add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    query_service: unsafe extern "system" fn(
        *mut c_void,
        *const GUID,
        *const GUID,
        *mut *mut c_void,
    ) -> HRESULT,
}

#[repr(C)]
struct SettingsCacheVtbl {
    _query_interface:
        unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    _add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    on_setting_changed: unsafe extern "system" fn(*mut c_void, i32) -> HRESULT,
}

struct ComScope {
    owned: bool,
}

impl ComScope {
    fn new() -> Self {
        let hr = unsafe { CoInitializeEx(null(), COINIT_MULTITHREADED as u32) };
        Self { owned: hr >= 0 }
    }
}

impl Drop for ComScope {
    fn drop(&mut self) {
        if self.owned {
            unsafe { CoUninitialize() };
        }
    }
}

struct SettingsCache {
    ptr: *mut c_void,
    _com: ComScope,
}

impl SettingsCache {
    fn connect() -> Option<Self> {
        let com = ComScope::new();
        let mut provider = null_mut();
        let hr = unsafe {
            CoCreateInstance(
                &CLSID_IMMERSIVE_SHELL,
                null_mut(),
                CLSCTX_LOCAL_SERVER,
                &IID_ISERVICE_PROVIDER,
                &mut provider,
            )
        };
        if hr < 0 || provider.is_null() {
            return None;
        }
        let mut cache = null_mut();
        unsafe {
            let vtable = *(provider as *const *const ServiceProviderVtbl);
            let hr = ((*vtable).query_service)(
                provider,
                &SID_SETTINGS_CACHE,
                &IID_SETTINGS_CACHE,
                &mut cache,
            );
            ((*vtable).release)(provider);
            if hr < 0 || cache.is_null() {
                return None;
            }
        }
        Some(Self {
            ptr: cache,
            _com: com,
        })
    }

    fn notify(&self, id: i32) {
        unsafe {
            let vtable = *(self.ptr as *const *const SettingsCacheVtbl);
            let _ = ((*vtable).on_setting_changed)(self.ptr, id);
        }
    }
}

impl Drop for SettingsCache {
    fn drop(&mut self) {
        unsafe {
            let vtable = *(self.ptr as *const *const SettingsCacheVtbl);
            let _ = ((*vtable).release)(self.ptr);
        }
    }
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

struct RegKey(HKEY);

impl RegKey {
    fn open(path: &str, access: u32) -> Option<Self> {
        let path = wide(path);
        let mut key = null_mut();
        let result =
            unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, path.as_ptr(), 0, access, &mut key) };
        (result == ERROR_SUCCESS && !key.is_null()).then_some(Self(key))
    }

    fn create(path: &str) -> Option<Self> {
        let path = wide(path);
        let mut key = null_mut();
        let result = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                path.as_ptr(),
                0,
                null(),
                REG_OPTION_NON_VOLATILE,
                KEY_READ | KEY_WRITE,
                null(),
                &mut key,
                null_mut(),
            )
        };
        (result == ERROR_SUCCESS && !key.is_null()).then_some(Self(key))
    }

    fn get_dword(&self, name: &str) -> Option<u32> {
        let name = wide(name);
        let mut kind = 0;
        let mut data = 0u32;
        let mut size = std::mem::size_of::<u32>() as u32;
        let result = unsafe {
            RegQueryValueExW(
                self.0,
                name.as_ptr(),
                null(),
                &mut kind,
                (&mut data as *mut u32).cast::<u8>(),
                &mut size,
            )
        };
        (result == ERROR_SUCCESS && kind == REG_DWORD && size == 4).then_some(data)
    }

    fn set_dword(&self, name: &str, value: u32) -> bool {
        let name = wide(name);
        let data = value.to_le_bytes();
        let result = unsafe {
            RegSetValueExW(
                self.0,
                name.as_ptr(),
                0,
                REG_DWORD,
                data.as_ptr(),
                data.len() as u32,
            )
        };
        result == ERROR_SUCCESS
    }

    fn delete_value(&self, name: &str) {
        let name = wide(name);
        unsafe {
            RegDeleteValueW(self.0, name.as_ptr());
        }
    }
}

impl Drop for RegKey {
    fn drop(&mut self) {
        unsafe {
            RegCloseKey(self.0);
        }
    }
}

#[derive(Clone, Copy)]
struct SettingBackup {
    name: &'static str,
    id: i32,
    value: Option<u32>,
}

fn read_backup() -> Option<[SettingBackup; 4]> {
    let key = RegKey::open(BACKUP_KEY, KEY_READ)?;
    if key.get_dword(ACTIVE_VALUE) != Some(1) {
        return None;
    }
    Some(std::array::from_fn(|index| {
        let (name, id) = SETTINGS[index];
        let value = match key.get_dword(name) {
            Some(ABSENT) | None => None,
            Some(value) => Some(value),
        };
        SettingBackup { name, id, value }
    }))
}

fn write_backup(backups: &[SettingBackup; 4]) -> bool {
    let Some(key) = RegKey::create(BACKUP_KEY) else {
        return false;
    };
    for setting in backups {
        if !key.set_dword(setting.name, setting.value.unwrap_or(ABSENT)) {
            return false;
        }
    }
    key.set_dword(ACTIVE_VALUE, 1)
}

fn clear_backup() {
    if let Some(key) = RegKey::open(BACKUP_KEY, KEY_SET_VALUE) {
        key.set_dword(ACTIVE_VALUE, 0);
    }
}

fn apply_backup(backups: &[SettingBackup; 4], cache: Option<&SettingsCache>) {
    if let Some(key) = RegKey::open(PTP_KEY, KEY_READ | KEY_WRITE) {
        for setting in backups {
            match setting.value {
                Some(value) => {
                    key.set_dword(setting.name, value);
                }
                None => key.delete_value(setting.name),
            }
            if let Some(cache) = cache {
                cache.notify(setting.id);
            }
        }
    }
    clear_backup();
}

/// Ripristina le gesture se un blocco precedente è terminato in modo anomalo.
pub fn recover() {
    if let Some(backups) = read_backup() {
        let cache = SettingsCache::connect();
        apply_backup(&backups, cache.as_ref());
    }
}

pub struct Suppression {
    cache: SettingsCache,
    backups: [SettingBackup; 4],
}

impl Drop for Suppression {
    fn drop(&mut self) {
        apply_backup(&self.backups, Some(&self.cache));
    }
}

/// Disattiva le gesture 3/4 dita; restituisce `None` se non c'è un precision
/// touchpad o il servizio di explorer non è raggiungibile (nessun danno fatto).
pub fn suppress() -> Option<Suppression> {
    recover();
    let cache = SettingsCache::connect()?;
    let key = RegKey::open(PTP_KEY, KEY_READ | KEY_WRITE)?;
    let backups: [SettingBackup; 4] = std::array::from_fn(|index| {
        let (name, id) = SETTINGS[index];
        SettingBackup {
            name,
            id,
            value: key.get_dword(name),
        }
    });
    if !write_backup(&backups) {
        return None;
    }
    if !backups.iter().all(|setting| key.set_dword(setting.name, 0)) {
        apply_backup(&backups, Some(&cache));
        return None;
    }
    for setting in &backups {
        cache.notify(setting.id);
    }
    Some(Suppression { cache, backups })
}
