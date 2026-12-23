import { describe, expect, it } from 'vitest';
import { createSoundState, reactToSound, SOUND_GATE, type SoundFrame, type SoundState } from './sound';

const silence: SoundFrame = { energy: 0, bass: 0, voice: 0 };

function step(
  state: SoundState,
  frame: SoundFrame,
  now: number,
  dt = 1 / 30,
  gate = SOUND_GATE,
): SoundState {
  const { hitBass: _bass, hitVoice: _voice, ...next } = reactToSound(state, frame, now, dt, gate);
  return next;
}

describe('reactToSound', () => {
  it('non reagisce al silenzio', () => {
    let state = createSoundState();
    for (let i = 0; i < 60; i += 1) {
      const update = reactToSound(state, silence, i / 30, 1 / 30);
      expect(update.hitBass).toBe(false);
      expect(update.hitVoice).toBe(false);
      state = update;
    }
  });

  it('segnala un picco di bassi dopo il silenzio, una volta sola', () => {
    const state = createSoundState();
    const first = reactToSound(state, { energy: 0.8, bass: 0.7, voice: 0.05 }, 1, 1 / 30);
    expect(first.hitBass).toBe(true);
    expect(first.hitVoice).toBe(false);

    const again = reactToSound(first, { energy: 0.8, bass: 0.7, voice: 0.05 }, 1.1, 1 / 30);
    expect(again.hitBass).toBe(false);
  });

  it('segnala un picco di voce quando arriva un suono medio', () => {
    let state = createSoundState();
    state = step(state, { energy: 0.05, bass: 0.02, voice: 0.03 }, 1);
    const update = reactToSound(state, { energy: 0.7, bass: 0.08, voice: 0.72 }, 1.05, 1 / 30);
    expect(update.hitVoice).toBe(true);
    expect(update.hitBass).toBe(false);
  });

  it('rispetta il cooldown per i picchi ravvicinati', () => {
    let state = createSoundState();
    const strong: SoundFrame = { energy: 0.9, bass: 0.85, voice: 0.1 };
    const first = reactToSound(state, strong, 2, 1 / 30);
    expect(first.hitBass).toBe(true);
    state = first;

    // Dieci frame di silenzio abbassano la media lenta, ma il cooldown blocca il nuovo picco.
    for (let i = 0; i < 8; i += 1) state = step(state, silence, 2.03 + i / 30);
    const tooSoon = reactToSound(state, strong, 2.3, 1 / 30);
    expect(tooSoon.hitBass).toBe(false);

    state = step(tooSoon, silence, 2.6);
    const later = reactToSound(state, strong, 2.7, 1 / 30);
    expect(later.hitBass).toBe(true);
  });

  it('con il filtro alzato ignora i suoni sotto soglia e lascia passare quelli forti', () => {
    const state = createSoundState();
    const quiet = reactToSound(state, { energy: 0.2, bass: 0.2, voice: 0.2 }, 1, 1 / 30, 0.5);
    expect(quiet.energy).toBe(0);
    expect(quiet.hitBass).toBe(false);
    expect(quiet.hitVoice).toBe(false);

    const loud = reactToSound(state, { energy: 0.8, bass: 0.7, voice: 0.05 }, 1, 1 / 30, 0.5);
    expect(loud.energy).toBeCloseTo(0.8);
    expect(loud.hitBass).toBe(true);
  });

  it('normalizza valori fuori scala o non finiti', () => {
    const state = createSoundState();
    const crazy = reactToSound(state, { energy: Number.NaN, bass: 4, voice: -3 }, 1, Number.NaN);
    expect(crazy.energy).toBe(0);
    expect(crazy.bass).toBe(0);
    expect(crazy.voice).toBe(0);
    expect(crazy.hitBass).toBe(false);
  });
});
