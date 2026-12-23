import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { isPreview } from './config';
import type { PlaygroundBatch } from './playground/input';
import {
  PLAYGROUND_EVENT,
  UNLOCKED_EVENT,
  onPreviewEvent,
  startPreviewGuard,
} from './preview';

export async function lockScreen(chord: string[]): Promise<void> {
  if (isPreview) {
    startPreviewGuard(chord);
    return;
  }
  await invoke('lock_screen', { chord });
}

export function onPlaygroundInput(handler: (batch: PlaygroundBatch) => void): Promise<() => void> {
  if (isPreview) {
    return Promise.resolve(onPreviewEvent<PlaygroundBatch>(PLAYGROUND_EVENT, handler));
  }
  return listen<PlaygroundBatch>(PLAYGROUND_EVENT, (event) => handler(event.payload));
}

const LOCK_REQUESTED_EVENT = 'lock-requested';

export function onUnlocked(handler: () => void): Promise<() => void> {
  if (isPreview) {
    return Promise.resolve(onPreviewEvent<string>(UNLOCKED_EVENT, () => handler()));
  }
  return listen<string>(UNLOCKED_EVENT, () => handler());
}

/** Il backend chiede di bloccare (tray, scorciatoia globale, rilevamento manata). */
export function onLockRequested(handler: (source: string) => void): Promise<() => void> {
  if (isPreview) return Promise.resolve(() => {});
  return listen<string>(LOCK_REQUESTED_EVENT, (event) => handler(event.payload));
}
