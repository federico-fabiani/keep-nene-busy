export interface KeyPress {
  vk: number;
  repeat: boolean;
}

/** Evento inviato dal backend ogni ~16 ms (o dal mock in modalità demo). */
export interface PlaygroundBatch {
  keys: KeyPress[];
  moves: [number, number][];
  clicks: [number, number, number][];
  wheels: [number, number, number, number][];
}

const GLYPHS: Record<number, string> = {
  0x20: '★',
  0x0d: '↵',
  0x09: '»',
  0x08: '⌫',
  0x1b: '✷',
  0x25: '←',
  0x26: '↑',
  0x27: '→',
  0x28: '↓',
  0x2c: '✳',
  0x2d: '⊕',
  0x2e: '⌦',
  0x24: '↖',
  0x23: '↘',
  0x21: '⇞',
  0x22: '⇟',
  0x10: '⇧',
  0xa0: '⇧',
  0xa1: '⇧',
  0x11: '⌃',
  0xa2: '⌃',
  0xa3: '⌃',
  0x12: '⌥',
  0xa4: '⌥',
  0xa5: '⌥',
};

export function keyGlyph(vk: number): string {
  if (vk >= 0x41 && vk <= 0x5a) return String.fromCharCode(vk);
  if (vk >= 0x30 && vk <= 0x39) return String.fromCharCode(vk);
  if (vk >= 0x60 && vk <= 0x69) return String.fromCharCode(vk - 0x60 + 48);
  if (vk >= 0x70 && vk <= 0x87) return `F${vk - 0x70 + 1}`;
  return GLYPHS[vk] ?? '✦';
}
