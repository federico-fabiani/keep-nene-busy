import { describe, expect, it } from 'vitest';
import {
  buildChord,
  chordToText,
  isSupportedTrigger,
  keyLabel,
  orderedModifiers,
  validateChord,
} from './chord';

describe('validateChord', () => {
  it('accetta almeno due modificatori più un tasto', () => {
    expect(validateChord(['ControlLeft', 'AltLeft', 'KeyQ'])).toBeNull();
    expect(validateChord(['ShiftLeft', 'AltLeft', 'F9'])).toBeNull();
    expect(validateChord(['ControlRight', 'ShiftRight', 'Space'])).toBeNull();
  });

  it('rifiuta combinazioni deboli o malformate', () => {
    expect(validateChord(['ControlLeft', 'KeyQ'])).not.toBeNull();
    expect(validateChord(['ControlLeft', 'AltLeft'])).not.toBeNull();
    expect(validateChord(['ShiftLeft', 'AltRight', 'KeyQ'])).not.toBeNull();
    expect(validateChord(['ControlLeft', 'AltLeft', 'AltRight'])).not.toBeNull();
    expect(validateChord(['ControlLeft', 'AltLeft', 'KeyQ', 'KeyW'])).not.toBeNull();
    expect(validateChord(['ControlLeft', 'ControlLeft', 'KeyQ'])).not.toBeNull();
  });
});

describe('etichette dei tasti', () => {
  it('formatta modificatori, lettere, numeri e tasti speciali', () => {
    expect(keyLabel('ControlLeft')).toBe('Ctrl');
    expect(keyLabel('AltLeft')).toBe('Alt');
    expect(keyLabel('ShiftRight')).toBe('Shift');
    expect(keyLabel('KeyQ')).toBe('Q');
    expect(keyLabel('Digit7')).toBe('7');
    expect(keyLabel('F12')).toBe('F12');
    expect(keyLabel('Space')).toBe('Spazio');
    expect(keyLabel('ArrowUp')).toBe('↑');
    expect(keyLabel('Numpad5')).toBe('Num 5');
  });

  it('riconosce solo i tasti finali supportati', () => {
    expect(isSupportedTrigger('KeyQ')).toBe(true);
    expect(isSupportedTrigger('F24')).toBe(true);
    expect(isSupportedTrigger('F25')).toBe(false);
    expect(isSupportedTrigger('F01')).toBe(false);
    expect(isSupportedTrigger('MetaLeft')).toBe(false);
    expect(isSupportedTrigger('AltRight')).toBe(false);
    expect(isSupportedTrigger('KeyAB')).toBe(false);
  });
});

describe('costruzione della combinazione', () => {
  it('ordina i modificatori e mette il tasto finale in coda', () => {
    expect(buildChord(new Set(['ShiftLeft', 'KeyQ', 'AltLeft']), 'KeyQ')).toEqual([
      'AltLeft',
      'ShiftLeft',
      'KeyQ',
    ]);
    expect(orderedModifiers(['ShiftRight', 'ControlLeft'])).toEqual(['ControlLeft', 'ShiftRight']);
  });

  it('produce il testo mostrato nella schermata di blocco', () => {
    expect(chordToText(['ControlLeft', 'AltLeft', 'KeyQ'])).toBe('Ctrl + Alt + Q');
  });
});
