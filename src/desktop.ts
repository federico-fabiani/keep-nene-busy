import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { isPreview } from './config';
import { onPreviewSoundFrame } from './preview';
import type { SoundFrame } from './playground/sound';
import { isMac } from './setup/chord';

export interface ShortcutStatus {
  shortcut: string;
  label: string;
  registered: boolean;
}

const SMASH_DETECT_KEY = 'nene-busy:smash-detect';

export function loadSmashDetectPreference(): boolean {
  try {
    return localStorage.getItem(SMASH_DETECT_KEY) === 'true';
  } catch {
    return false;
  }
}

export function saveSmashDetectPreference(enabled: boolean): void {
  try {
    localStorage.setItem(SMASH_DETECT_KEY, String(enabled));
  } catch {
    // Se lo storage non è disponibile la preferenza vale solo per questa sessione.
  }
}

const SOUND_REACTION_KEY = 'nene-busy:sound-reaction';
const SOUND_FRAME_EVENT = 'sound-level';

export function loadSoundReactionPreference(): boolean {
  try {
    return localStorage.getItem(SOUND_REACTION_KEY) === 'true';
  } catch {
    return false;
  }
}

export function saveSoundReactionPreference(enabled: boolean): void {
  try {
    localStorage.setItem(SOUND_REACTION_KEY, String(enabled));
  } catch {
    // Se lo storage non è disponibile la preferenza vale solo per questa sessione.
  }
}

export async function getAutostartSetting(): Promise<boolean> {
  if (isPreview) return false;
  return invoke<boolean>('get_autostart');
}

export async function setAutostartSetting(enabled: boolean): Promise<void> {
  if (isPreview) return;
  await invoke('set_autostart', { enabled });
}

export async function getShortcutStatus(): Promise<ShortcutStatus> {
  if (isPreview) {
    return {
      shortcut: 'CommandOrControl+Alt+Shift+F12',
      label: isMac ? '⌘ + ⌥ + Shift + F12' : 'Ctrl + Alt + Shift + F12',
      registered: true,
    };
  }
  return invoke<ShortcutStatus>('get_shortcut_status');
}

export async function setSmashDetection(enabled: boolean): Promise<void> {
  if (isPreview) return;
  await invoke('set_smash_detection', { enabled });
}

export async function setSoundReaction(enabled: boolean): Promise<void> {
  if (isPreview) return;
  await invoke('set_sound_reaction', { enabled });
}

export async function onSoundFrame(handler: (frame: SoundFrame) => void): Promise<() => void> {
  if (isPreview) return onPreviewSoundFrame(handler);
  return listen<SoundFrame>(SOUND_FRAME_EVENT, (event) => handler(event.payload));
}

export async function takeLockRequest(): Promise<boolean> {
  if (isPreview) return false;
  return invoke<boolean>('take_lock_request');
}
