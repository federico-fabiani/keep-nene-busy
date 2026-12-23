export interface SoundFrame {
  energy: number;
  bass: number;
  voice: number;
}

/**
 * Filtro anti-rumore: sotto questa soglia (0..1) i suoni vengono ignorati.
 * Per ora e' spento (0 = reagisce a tutto); alzalo per ignorare il rumore di fondo.
 */
export const SOUND_GATE = 0;

const SLOW_TAU_SECONDS = 0.45;
const BASS_RISE = 0.16;
const VOICE_RISE = 0.14;
const MIN_BASS = 0.22;
const MIN_VOICE = 0.18;
const BASS_COOLDOWN_SECONDS = 0.38;
const VOICE_COOLDOWN_SECONDS = 0.3;

export interface SoundState {
  energy: number;
  bass: number;
  voice: number;
  slowBass: number;
  slowVoice: number;
  lastBassAt: number;
  lastVoiceAt: number;
}

export interface SoundUpdate extends SoundState {
  hitBass: boolean;
  hitVoice: boolean;
}

export function createSoundState(): SoundState {
  return {
    energy: 0,
    bass: 0,
    voice: 0,
    slowBass: 0,
    slowVoice: 0,
    lastBassAt: Number.NEGATIVE_INFINITY,
    lastVoiceAt: Number.NEGATIVE_INFINITY,
  };
}

function clamp01(value: number): number {
  return Number.isFinite(value) ? Math.min(1, Math.max(0, value)) : 0;
}

/**
 * Aggiorna le medie lente di bassi e voci e segnala quando c'e' un picco
 * (onset) abbastanza deciso da far partire un'increspatura sullo sfondo.
 */
export function reactToSound(
  state: SoundState,
  frame: SoundFrame,
  now: number,
  dt: number,
  gate = SOUND_GATE,
): SoundUpdate {
  const rawEnergy = clamp01(frame.energy);
  const open = rawEnergy > 0 && rawEnergy >= clamp01(gate);
  const energy = open ? rawEnergy : 0;
  const bass = open ? clamp01(frame.bass) : 0;
  const voice = open ? clamp01(frame.voice) : 0;

  const step = Number.isFinite(dt) ? Math.min(0.25, Math.max(0.001, dt)) : 0.033;
  const follow = 1 - Math.exp(-step / SLOW_TAU_SECONDS);
  const riseBass = bass - state.slowBass;
  const riseVoice = voice - state.slowVoice;
  const slowBass = state.slowBass + riseBass * follow;
  const slowVoice = state.slowVoice + riseVoice * follow;

  const hitBass =
    open &&
    bass >= MIN_BASS &&
    riseBass >= BASS_RISE &&
    now - state.lastBassAt >= BASS_COOLDOWN_SECONDS;
  const hitVoice =
    open &&
    voice >= MIN_VOICE &&
    riseVoice >= VOICE_RISE &&
    now - state.lastVoiceAt >= VOICE_COOLDOWN_SECONDS;

  return {
    energy,
    bass,
    voice,
    slowBass,
    slowVoice,
    lastBassAt: hitBass ? now : state.lastBassAt,
    lastVoiceAt: hitVoice ? now : state.lastVoiceAt,
    hitBass,
    hitVoice,
  };
}
