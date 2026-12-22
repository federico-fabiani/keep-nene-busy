export const MODIFIER_LABELS: Record<string, string> = {
  ControlLeft: 'Ctrl',
  ControlRight: 'Ctrl',
  AltLeft: 'Alt',
  ShiftLeft: 'Shift',
  ShiftRight: 'Shift',
};

const MODIFIER_ORDER = ['ControlLeft', 'ControlRight', 'AltLeft', 'ShiftLeft', 'ShiftRight'];

const SPECIAL_LABELS: Record<string, string> = {
  Space: 'Spazio',
  Enter: 'Invio',
  Tab: 'Tab',
  Backspace: 'Canc',
  Escape: 'Esc',
  Delete: 'Canc',
  Insert: 'Ins',
  Home: 'Home',
  End: 'Fine',
  PageUp: 'Pag su',
  PageDown: 'Pag giù',
  ArrowLeft: '←',
  ArrowUp: '↑',
  ArrowRight: '→',
  ArrowDown: '↓',
  Minus: '-',
  Equal: '=',
  BracketLeft: '[',
  BracketRight: ']',
  Backslash: '\\',
  Semicolon: ';',
  Quote: "'",
  Backquote: '`',
  Comma: ',',
  Period: '.',
  Slash: '/',
  Numpad0: 'Num 0',
  Numpad1: 'Num 1',
  Numpad2: 'Num 2',
  Numpad3: 'Num 3',
  Numpad4: 'Num 4',
  Numpad5: 'Num 5',
  Numpad6: 'Num 6',
  Numpad7: 'Num 7',
  Numpad8: 'Num 8',
  Numpad9: 'Num 9',
  NumpadMultiply: 'Num *',
  NumpadAdd: 'Num +',
  NumpadSubtract: 'Num −',
  NumpadDecimal: 'Num .',
  NumpadDivide: 'Num /',
};

export function isModifierCode(code: string): boolean {
  return code in MODIFIER_LABELS;
}

export function isSupportedTrigger(code: string): boolean {
  return (
    /^Key[A-Z]$/.test(code) ||
    /^Digit[0-9]$/.test(code) ||
    /^F([1-9]|1[0-9]|2[0-4])$/.test(code) ||
    code in SPECIAL_LABELS
  );
}

export const isMac =
  typeof navigator !== 'undefined' && /Mac OS X/.test(navigator.userAgent);
export const isLinux =
  typeof navigator !== 'undefined' && /Linux/.test(navigator.userAgent) && !/Android/.test(navigator.userAgent);

/** Sui MacBook il tasto Alt si chiama Option (simbolo ⌥). */
export const ALT_LABEL = isMac ? 'Option' : 'Alt';

export function keyLabel(code: string): string {
  if (isModifierCode(code)) return code === 'AltLeft' && isMac ? ALT_LABEL : MODIFIER_LABELS[code];
  if (/^Key[A-Z]$/.test(code)) return code.slice(3);
  if (/^Digit[0-9]$/.test(code)) return code.slice(5);
  if (/^F([1-9]|1[0-9]|2[0-4])$/.test(code)) return code;
  return SPECIAL_LABELS[code] ?? '?';
}

export function orderedModifiers(codes: Iterable<string>): string[] {
  const held = new Set(codes);
  return MODIFIER_ORDER.filter((code) => held.has(code));
}

/** Restituisce un messaggio d'errore, oppure null se la combinazione è valida. */
export function validateChord(codes: string[]): string | null {
  if (new Set(codes).size !== codes.length) {
    return 'La combinazione contiene tasti ripetuti.';
  }
  const modifiers = codes.filter(isModifierCode);
  const triggers = codes.filter((code) => !isModifierCode(code));
  if (modifiers.length < 2) {
    return `Servono almeno due modificatori: Ctrl, ${ALT_LABEL} o Shift.`;
  }
  if (triggers.length !== 1) {
    return 'Aggiungi un solo tasto finale, oltre ai modificatori.';
  }
  if (!isSupportedTrigger(triggers[0])) {
    return 'Questo tasto non è supportato: usa lettere, numeri, F1–F24, frecce o Spazio.';
  }
  return null;
}

export function buildChord(modifiers: Iterable<string>, trigger: string): string[] {
  return [...orderedModifiers(modifiers), trigger];
}

export function chordToText(codes: string[]): string {
  return codes.map(keyLabel).join(' + ');
}

const STORAGE_KEY = 'nene-busy:chord';

export function loadChord(): string[] | null {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) return null;
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed) || !parsed.every((token): token is string => typeof token === 'string')) {
      return null;
    }
    return validateChord(parsed) === null ? parsed : null;
  } catch {
    return null;
  }
}

export function saveChord(chord: string[]): void {
  try {
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(chord));
  } catch {
    // Storage non disponibile: la combinazione vale solo per questa sessione.
  }
}
