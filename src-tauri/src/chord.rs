//! Validazione della combinazione di sblocco e logica dei tasti premuti.
//! Non dipende da Windows: e' coperta dai test unitari.

pub const VK_TAB: u16 = 0x09;
const VK_SHIFT: u16 = 0x10;
const VK_CONTROL: u16 = 0x11;
const VK_MENU: u16 = 0x12;
const VK_ESCAPE: u16 = 0x1B;
const VK_LSHIFT: u16 = 0xA0;
const VK_RSHIFT: u16 = 0xA1;
const VK_LCONTROL: u16 = 0xA2;
const VK_RCONTROL: u16 = 0xA3;
const VK_LMENU: u16 = 0xA4;

const MODIFIER_TOKENS: [&str; 5] = [
    "ControlLeft",
    "ControlRight",
    "AltLeft",
    "ShiftLeft",
    "ShiftRight",
];

const SPECIAL_KEYS: [(&str, u16); 38] = [
    ("Space", 0x20),
    ("Enter", 0x0D),
    ("Tab", VK_TAB),
    ("Backspace", 0x08),
    ("Escape", VK_ESCAPE),
    ("Delete", 0x2E),
    ("Insert", 0x2D),
    ("Home", 0x24),
    ("End", 0x23),
    ("PageUp", 0x21),
    ("PageDown", 0x22),
    ("ArrowLeft", 0x25),
    ("ArrowUp", 0x26),
    ("ArrowRight", 0x27),
    ("ArrowDown", 0x28),
    ("Minus", 0xBD),
    ("Equal", 0xBB),
    ("BracketLeft", 0xDB),
    ("BracketRight", 0xDD),
    ("Backslash", 0xDC),
    ("Semicolon", 0xBA),
    ("Quote", 0xDE),
    ("Backquote", 0xC0),
    ("Comma", 0xBC),
    ("Period", 0xBE),
    ("Slash", 0xBF),
    ("Numpad0", 0x60),
    ("Numpad1", 0x61),
    ("Numpad2", 0x62),
    ("Numpad3", 0x63),
    ("Numpad4", 0x64),
    ("Numpad5", 0x65),
    ("Numpad6", 0x66),
    ("Numpad7", 0x67),
    ("Numpad8", 0x68),
    ("Numpad9", 0x69),
    ("NumpadMultiply", 0x6A),
    ("NumpadAdd", 0x6B),
];

const NUMPAD_EXTRA: [(&str, u16); 3] = [
    ("NumpadSubtract", 0x6D),
    ("NumpadDecimal", 0x6E),
    ("NumpadDivide", 0x6F),
];

/// Traduce un `KeyboardEvent.code` del browser nel virtual-key code di Windows.
pub fn vk_for_token(token: &str) -> Option<u16> {
    if token == "AltRight" {
        // AltGr su Windows genera Ctrl sinistro + Alt destro: non deve poter
        // completare una combinazione di sblocco con un solo tasto fisico.
        return None;
    }
    if let Some(vk) = modifier_vk(token) {
        return Some(vk);
    }
    if let Some(letter) = token.strip_prefix("Key") {
        let mut chars = letter.chars();
        return match (chars.next(), chars.next()) {
            (Some(c @ 'A'..='Z'), None) => Some(0x41 + (c as u16 - b'A' as u16)),
            _ => None,
        };
    }
    if let Some(digit) = token.strip_prefix("Digit") {
        let mut chars = digit.chars();
        return match (chars.next(), chars.next()) {
            (Some(c @ '0'..='9'), None) => Some(0x30 + (c as u16 - b'0' as u16)),
            _ => None,
        };
    }
    if let Some(number) = token.strip_prefix('F') {
        if let Ok(n) = number.parse::<u16>()
            && (1..=24).contains(&n)
            && number == n.to_string()
        {
            return Some(0x70 + n - 1);
        }
        return None;
    }
    SPECIAL_KEYS
        .iter()
        .chain(NUMPAD_EXTRA.iter())
        .find(|(name, _)| *name == token)
        .map(|(_, vk)| *vk)
}

/// Traduce un keycode fisico di macOS (Carbon/CGKeyCode) nello stesso
/// virtual-key code usato da `vk_for_token`: cosi' la combinazione, i testi e
/// i glifi del canvas restano identici su Windows e macOS.
#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
pub fn vk_for_macos_keycode(keycode: u16) -> Option<u16> {
    let vk = match keycode {
        0x00 => 0x41, // A
        0x01 => 0x53, // S
        0x02 => 0x44, // D
        0x03 => 0x46, // F
        0x04 => 0x48, // H
        0x05 => 0x47, // G
        0x06 => 0x5A, // Z
        0x07 => 0x58, // X
        0x08 => 0x43, // C
        0x09 => 0x56, // V
        0x0B => 0x42, // B
        0x0C => 0x51, // Q
        0x0D => 0x57, // W
        0x0E => 0x45, // E
        0x0F => 0x52, // R
        0x10 => 0x59, // Y
        0x11 => 0x54, // T
        0x12 => 0x31, // 1
        0x13 => 0x32, // 2
        0x14 => 0x33, // 3
        0x15 => 0x34, // 4
        0x16 => 0x36, // 6
        0x17 => 0x35, // 5
        0x18 => 0xBB, // =
        0x19 => 0x39, // 9
        0x1A => 0x37, // 7
        0x1B => 0xBD, // -
        0x1C => 0x38, // 8
        0x1D => 0x30, // 0
        0x1E => 0xDD, // ]
        0x1F => 0x4F, // O
        0x20 => 0x55, // U
        0x21 => 0xDB, // [
        0x22 => 0x49, // I
        0x23 => 0x50, // P
        0x24 => 0x0D, // Invio
        0x25 => 0x4C, // L
        0x26 => 0x4A, // J
        0x27 => 0xDE, // '
        0x28 => 0x4B, // K
        0x29 => 0xBA, // ;
        0x2A => 0xDC, // \
        0x2B => 0xBC, // ,
        0x2C => 0xBF, // /
        0x2D => 0x4E, // N
        0x2E => 0x4D, // M
        0x2F => 0xBE, // .
        0x30 => VK_TAB,
        0x31 => 0x20, // Spazio
        0x32 => 0xC0, // `
        0x33 => 0x08, // Backspace
        0x35 => VK_ESCAPE,
        0x38 => VK_LSHIFT,
        0x3A => VK_LMENU, // Option sinistra
        0x3B => VK_LCONTROL,
        0x3C => VK_RSHIFT,
        0x3D => 0xA5, // Option destra (VK_RMENU): non vale come Alt sinistro
        0x3E => VK_RCONTROL,
        0x40 => 0x80, // F17
        0x41 => 0x6E, // Num .
        0x43 => 0x6A, // Num *
        0x45 => 0x6B, // Num +
        0x4B => 0x6F, // Num /
        0x4C => 0x0D, // Invio del tastierino
        0x4E => 0x6D, // Num -
        0x4F => 0x81, // F18
        0x50 => 0x82, // F19
        0x52 => 0x60, // Num 0
        0x53 => 0x61, // Num 1
        0x54 => 0x62, // Num 2
        0x55 => 0x63, // Num 3
        0x56 => 0x64, // Num 4
        0x57 => 0x65, // Num 5
        0x58 => 0x66, // Num 6
        0x59 => 0x67, // Num 7
        0x5A => 0x83, // F20
        0x5B => 0x68, // Num 8
        0x5C => 0x69, // Num 9
        0x60 => 0x74, // F5
        0x61 => 0x75, // F6
        0x62 => 0x76, // F7
        0x63 => 0x72, // F3
        0x64 => 0x77, // F8
        0x65 => 0x78, // F9
        0x67 => 0x7A, // F11
        0x69 => 0x7C, // F13
        0x6A => 0x7F, // F16
        0x6B => 0x7D, // F14
        0x6D => 0x79, // F10
        0x6F => 0x7B, // F12
        0x71 => 0x7E, // F15
        0x72 => 0x2D, // Help/Ins
        0x73 => 0x24, // Home
        0x74 => 0x21, // Pag su
        0x75 => 0x2E, // Canc (forward delete)
        0x76 => 0x73, // F4
        0x77 => 0x23, // Fine
        0x78 => 0x71, // F2
        0x79 => 0x22, // Pag giu'
        0x7A => 0x70, // F1
        0x7B => 0x25, // Freccia sinistra
        0x7C => 0x27, // Freccia destra
        0x7D => 0x28, // Freccia giu'
        0x7E => 0x26, // Freccia su
        _ => return None,
    };
    Some(vk)
}

/// Keycode macOS da ascoltare per un dato virtual-key code, se esiste.
#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
pub fn macos_keycode_for_vk(vk: u16) -> Option<u16> {
    (0u16..=0x7F).find(|&keycode| vk_for_macos_keycode(keycode) == Some(vk))
}

/// Traduce un keysym X11 (layout corrente) nello stesso virtual-key code usato
/// da `vk_for_token`: cosi' la combinazione, i testi e i glifi del canvas
/// restano identici su Windows, macOS e Linux.
#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
pub fn vk_for_linux_keysym(keysym: u32) -> Option<u16> {
    let vk = match keysym {
        0x20 => 0x20,            // Spazio
        0xff0d | 0xff8d => 0x0D, // Invio e Invio del tastierino
        0xff09 => VK_TAB,
        0xff08 => 0x08, // Backspace
        0xff1b => VK_ESCAPE,
        0xffff => 0x2E,                                     // Canc
        0xff63 => 0x2D,                                     // Ins
        0xff50 => 0x24,                                     // Home
        0xff57 => 0x23,                                     // Fine
        0xff55 => 0x21,                                     // Pag su
        0xff56 => 0x22,                                     // Pag giu'
        0xff51 => 0x25,                                     // Freccia sinistra
        0xff52 => 0x26,                                     // Freccia su
        0xff53 => 0x27,                                     // Freccia destra
        0xff54 => 0x28,                                     // Freccia giu'
        0x2d => 0xBD,                                       // -
        0x3d => 0xBB,                                       // =
        0x5b => 0xDB,                                       // [
        0x5d => 0xDD,                                       // ]
        0x5c => 0xDC,                                       // \
        0x3b => 0xBA,                                       // ;
        0x27 => 0xDE,                                       // '
        0x60 => 0xC0,                                       // `
        0x2c => 0xBC,                                       // ,
        0x2e => 0xBE,                                       // .
        0x2f => 0xBF,                                       // /
        0xffb0..=0xffb9 => 0x60 + (keysym - 0xffb0) as u16, // Num 0..9
        0xffaa => 0x6A,                                     // Num *
        0xffab => 0x6B,                                     // Num +
        0xffad => 0x6D,                                     // Num -
        0xffae => 0x6E,                                     // Num .
        0xffaf => 0x6F,                                     // Num /
        0xffbe..=0xffd5 => 0x70 + (keysym - 0xffbe) as u16, // F1..F24
        0xffe1 => VK_LSHIFT,
        0xffe2 => VK_RSHIFT,
        0xffe3 => VK_LCONTROL,
        0xffe4 => VK_RCONTROL,
        0xffe9 => VK_LMENU,                           // Alt sinistra
        0xffea => 0xA5,                               // Alt destra: non vale come Alt sinistro
        0x61..=0x7a => 0x41 + (keysym - 0x61) as u16, // a..z
        0x41..=0x5a => 0x41 + (keysym - 0x41) as u16, // A..Z
        0x30..=0x39 => keysym as u16,
        _ => return None,
    };
    Some(vk)
}

/// Keysym X11 (layout US) corrispondente a un virtual-key code, se esiste.
#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
pub fn linux_keysym_for_vk(vk: u16) -> Option<u32> {
    let keysym = match vk {
        0x20 => 0x20,
        0x0D => 0xff0d,
        VK_TAB => 0xff09,
        0x08 => 0xff08,
        VK_ESCAPE => 0xff1b,
        0x2E => 0xffff,
        0x2D => 0xff63,
        0x24 => 0xff50,
        0x23 => 0xff57,
        0x21 => 0xff55,
        0x22 => 0xff56,
        0x25 => 0xff51,
        0x26 => 0xff52,
        0x27 => 0xff53,
        0x28 => 0xff54,
        0xBD => 0x2d,
        0xBB => 0x3d,
        0xDB => 0x5b,
        0xDD => 0x5d,
        0xDC => 0x5c,
        0xBA => 0x3b,
        0xDE => 0x27,
        0xC0 => 0x60,
        0xBC => 0x2c,
        0xBE => 0x2e,
        0xBF => 0x2f,
        0x60..=0x69 => 0xffb0 + (vk - 0x60) as u32, // Num 0..9
        0x6A => 0xffaa,
        0x6B => 0xffab,
        0x6D => 0xffad,
        0x6E => 0xffae,
        0x6F => 0xffaf,
        0x70..=0x87 => 0xffbe + (vk - 0x70) as u32, // F1..F24
        VK_LSHIFT => 0xffe1,
        VK_RSHIFT => 0xffe2,
        VK_LCONTROL => 0xffe3,
        VK_RCONTROL => 0xffe4,
        VK_LMENU => 0xffe9,
        0xA5 => 0xffea,
        0x41..=0x5A => 0x61 + (vk - 0x41) as u32, // A..Z
        0x30..=0x39 => vk as u32,
        _ => return None,
    };
    Some(keysym)
}

fn modifier_vk(token: &str) -> Option<u16> {
    match token {
        "ControlLeft" => Some(VK_LCONTROL),
        "ControlRight" => Some(VK_RCONTROL),
        "AltLeft" => Some(VK_LMENU),
        "ShiftLeft" => Some(VK_LSHIFT),
        "ShiftRight" => Some(VK_RSHIFT),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chord {
    keys: Vec<u16>,
}

impl Chord {
    #[cfg(target_os = "macos")]
    pub fn keys(&self) -> &[u16] {
        &self.keys
    }

    /// Accetta token `KeyboardEvent.code`: almeno due modificatori (Ctrl/Alt/Shift)
    /// piu' esattamente un tasto finale.
    pub fn parse(tokens: &[String]) -> Result<Self, String> {
        let mut unique = tokens.to_vec();
        unique.sort();
        unique.dedup();
        if unique.len() != tokens.len() {
            return Err("La combinazione contiene tasti ripetuti.".into());
        }

        let mut keys = Vec::with_capacity(unique.len());
        let mut modifiers = 0usize;
        let mut triggers = 0usize;
        for token in &unique {
            let vk = vk_for_token(token).ok_or_else(|| format!("Tasto non supportato: {token}"))?;
            if MODIFIER_TOKENS.contains(&token.as_str()) {
                modifiers += 1;
            } else {
                triggers += 1;
            }
            keys.push(vk);
        }

        if triggers != 1 {
            return Err(
                "La combinazione deve avere un solo tasto finale, oltre ai modificatori.".into(),
            );
        }
        if modifiers < 2 {
            return Err("Servono almeno due modificatori: Ctrl, Alt o Shift.".into());
        }

        keys.sort_unstable();
        keys.dedup();
        Ok(Self { keys })
    }
}

#[derive(Debug, Clone)]
pub struct ChordMatcher {
    chord: Vec<u16>,
    pressed: [bool; 256],
}

impl Default for ChordMatcher {
    fn default() -> Self {
        Self {
            chord: Vec::new(),
            pressed: [false; 256],
        }
    }
}

impl ChordMatcher {
    pub fn new(chord: &Chord) -> Self {
        Self {
            chord: chord.keys.clone(),
            pressed: [false; 256],
        }
    }

    pub fn is_pressed(&self, vk: u16) -> bool {
        self.pressed.get(vk as usize).copied().unwrap_or(false)
    }

    pub fn key_down(&mut self, vk: u16) -> bool {
        if let Some(slot) = self.pressed.get_mut(vk as usize) {
            *slot = true;
        }
        self.is_unlocked()
    }

    pub fn key_up(&mut self, vk: u16) {
        if let Some(slot) = self.pressed.get_mut(vk as usize) {
            *slot = false;
        }
    }

    pub fn is_unlocked(&self) -> bool {
        self.chord_held() || self.emergency_held()
    }

    pub fn chord_held(&self) -> bool {
        !self.chord.is_empty() && self.chord.iter().all(|&vk| self.is_pressed(vk))
    }

    /// Uscita di sicurezza fissa: Ctrl + Alt (sinistro) + Shift + Esc.
    /// L'Alt destro (AltGr) non conta, cosi' non si sblocca per sbaglio.
    pub fn emergency_held(&self) -> bool {
        let ctrl = self.is_pressed(VK_LCONTROL)
            || self.is_pressed(VK_RCONTROL)
            || self.is_pressed(VK_CONTROL);
        let alt = self.is_pressed(VK_LMENU) || self.is_pressed(VK_MENU);
        let shift =
            self.is_pressed(VK_LSHIFT) || self.is_pressed(VK_RSHIFT) || self.is_pressed(VK_SHIFT);
        ctrl && alt && shift && self.is_pressed(VK_ESCAPE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn maps_common_tokens() {
        assert_eq!(vk_for_token("KeyQ"), Some(0x51));
        assert_eq!(vk_for_token("Digit7"), Some(0x37));
        assert_eq!(vk_for_token("F12"), Some(0x7B));
        assert_eq!(vk_for_token("F25"), None);
        assert_eq!(vk_for_token("F01"), None);
        assert_eq!(vk_for_token("Space"), Some(0x20));
        assert_eq!(vk_for_token("Numpad5"), Some(0x65));
        assert_eq!(vk_for_token("NumpadDivide"), Some(0x6F));
        assert_eq!(vk_for_token("ControlLeft"), Some(VK_LCONTROL));
        assert_eq!(vk_for_token("AltRight"), None);
        assert_eq!(vk_for_token("MetaLeft"), None);
        assert_eq!(vk_for_token("KeyAB"), None);
    }

    #[test]
    fn parses_default_chord() {
        let chord = Chord::parse(&tokens(&["ControlLeft", "AltLeft", "KeyQ"])).unwrap();
        assert_eq!(chord.keys, vec![0x51, VK_LCONTROL, VK_LMENU]);
    }

    #[test]
    fn rejects_unsafe_chords() {
        assert!(Chord::parse(&tokens(&["ControlLeft", "KeyQ"])).is_err());
        assert!(Chord::parse(&tokens(&["ControlLeft", "ControlLeft", "KeyQ"])).is_err());
        assert!(Chord::parse(&tokens(&["ControlLeft", "AltRight", "KeyQ"])).is_err());
        assert!(Chord::parse(&tokens(&["ControlLeft", "AltLeft", "KeyQ", "KeyW"])).is_err());
        assert!(Chord::parse(&tokens(&["ControlLeft", "AltLeft", "ControlRight"])).is_err());
    }

    #[test]
    fn unlocks_only_when_all_keys_are_down() {
        let chord = Chord::parse(&tokens(&["ControlLeft", "AltLeft", "KeyQ"])).unwrap();
        let mut matcher = ChordMatcher::new(&chord);
        assert!(!matcher.key_down(VK_LCONTROL));
        assert!(!matcher.key_down(VK_LMENU));
        assert!(!matcher.key_down(VK_RCONTROL));
        assert!(!matcher.key_down(0x51 - 1));
        assert!(matcher.key_down(0x51));
        matcher.key_up(0x51);
        assert!(!matcher.is_unlocked());
    }

    #[test]
    fn maps_macos_keycodes() {
        assert_eq!(vk_for_macos_keycode(0x00), Some(0x41)); // A
        assert_eq!(vk_for_macos_keycode(0x0C), Some(0x51)); // Q
        assert_eq!(vk_for_macos_keycode(0x24), Some(0x0D)); // Invio
        assert_eq!(vk_for_macos_keycode(0x35), Some(VK_ESCAPE));
        assert_eq!(vk_for_macos_keycode(0x3A), Some(VK_LMENU)); // Option
        assert_eq!(vk_for_macos_keycode(0x3B), Some(VK_LCONTROL));
        assert_eq!(vk_for_macos_keycode(0x7E), Some(0x26)); // Freccia su
        assert_eq!(vk_for_macos_keycode(0x37), None); // Command
        assert_eq!(macos_keycode_for_vk(0x41), Some(0x00));
        assert_eq!(macos_keycode_for_vk(VK_LMENU), Some(0x3A));
        assert_eq!(macos_keycode_for_vk(VK_ESCAPE), Some(0x35));
        assert_eq!(macos_keycode_for_vk(0x84), None); // F21 non esiste su macOS
    }

    #[test]
    fn every_supported_token_has_a_macos_key() {
        let mut tokens: Vec<String> = MODIFIER_TOKENS.iter().map(|s| s.to_string()).collect();
        tokens.extend((b'A'..=b'Z').map(|c| format!("Key{}", c as char)));
        tokens.extend((b'0'..=b'9').map(|c| format!("Digit{}", c as char)));
        tokens.extend((1..=20).map(|n| format!("F{n}")));
        tokens.extend(SPECIAL_KEYS.iter().map(|(name, _)| name.to_string()));
        tokens.extend(NUMPAD_EXTRA.iter().map(|(name, _)| name.to_string()));

        for token in tokens {
            let vk = vk_for_token(&token).unwrap_or_else(|| panic!("token {token} senza vk"));
            let keycode = macos_keycode_for_vk(vk)
                .unwrap_or_else(|| panic!("token {token} senza keycode macOS"));
            assert_eq!(
                vk_for_macos_keycode(keycode),
                Some(vk),
                "round trip {token}"
            );
        }
    }

    #[test]
    fn maps_linux_keysyms() {
        assert_eq!(vk_for_linux_keysym(0x61), Some(0x41)); // a
        assert_eq!(vk_for_linux_keysym(0x71), Some(0x51)); // q
        assert_eq!(vk_for_linux_keysym(0x51), Some(0x51)); // Q
        assert_eq!(vk_for_linux_keysym(0xff0d), Some(0x0D)); // Invio
        assert_eq!(vk_for_linux_keysym(0xff1b), Some(VK_ESCAPE));
        assert_eq!(vk_for_linux_keysym(0xffe9), Some(VK_LMENU)); // Alt sinistra
        assert_eq!(vk_for_linux_keysym(0xffe3), Some(VK_LCONTROL));
        assert_eq!(vk_for_linux_keysym(0xffd5), Some(0x87)); // F24
        assert_eq!(vk_for_linux_keysym(0xffeb), None); // Super
        assert_eq!(vk_for_linux_keysym(0xfe03), None); // AltGr
        assert_eq!(linux_keysym_for_vk(0x41), Some(0x61));
        assert_eq!(linux_keysym_for_vk(VK_LMENU), Some(0xffe9));
        assert_eq!(linux_keysym_for_vk(VK_ESCAPE), Some(0xff1b));
        assert_eq!(linux_keysym_for_vk(0x87), Some(0xffd5));
    }

    #[test]
    fn every_supported_token_has_a_linux_keysym() {
        let mut tokens: Vec<String> = MODIFIER_TOKENS.iter().map(|s| s.to_string()).collect();
        tokens.extend((b'A'..=b'Z').map(|c| format!("Key{}", c as char)));
        tokens.extend((b'0'..=b'9').map(|c| format!("Digit{}", c as char)));
        tokens.extend((1..=24).map(|n| format!("F{n}")));
        tokens.extend(SPECIAL_KEYS.iter().map(|(name, _)| name.to_string()));
        tokens.extend(NUMPAD_EXTRA.iter().map(|(name, _)| name.to_string()));

        for token in tokens {
            let vk = vk_for_token(&token).unwrap_or_else(|| panic!("token {token} senza vk"));
            let keysym =
                linux_keysym_for_vk(vk).unwrap_or_else(|| panic!("token {token} senza keysym X11"));
            assert_eq!(vk_for_linux_keysym(keysym), Some(vk), "round trip {token}");
        }
    }

    #[test]
    fn emergency_chord_requires_left_alt() {
        let chord = Chord::parse(&tokens(&["ControlLeft", "ShiftLeft", "KeyA"])).unwrap();
        let mut matcher = ChordMatcher::new(&chord);
        for vk in [VK_LCONTROL, VK_RCONTROL, 0xA5, VK_LSHIFT, VK_ESCAPE] {
            matcher.key_down(vk);
        }
        assert!(
            !matcher.is_unlocked(),
            "AltGr non deve valere come Alt sinistro"
        );
        matcher.key_down(VK_LMENU);
        assert!(matcher.emergency_held());
        assert!(matcher.is_unlocked());
    }
}
