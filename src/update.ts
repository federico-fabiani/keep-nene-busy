import { invoke } from '@tauri-apps/api/core';
import { check, type Update } from '@tauri-apps/plugin-updater';
import { isPreview } from './config';

let checked = false;

/** Controlla gli aggiornamenti una sola volta per sessione, all'avvio. */
export async function checkForUpdateOnce(): Promise<Update | null> {
  if (isPreview || checked) return null;
  checked = true;
  try {
    return await check();
  } catch {
    // Offline o endpoint non raggiungibile: l'app parte normalmente.
    return null;
  }
}

export async function installUpdate(
  update: Update,
  onProgress: (percent: number | null) => void,
): Promise<void> {
  let total: number | undefined;
  let received = 0;
  await update.downloadAndInstall((event) => {
    if (event.event === 'Started') {
      total = event.data.contentLength;
      onProgress(total ? 0 : null);
    } else if (event.event === 'Progress') {
      received += event.data.chunkLength;
      onProgress(total ? Math.min(99, Math.round((received / total) * 100)) : null);
    } else {
      onProgress(100);
    }
  });
}

export async function openReleasePage(): Promise<void> {
  if (isPreview) return;
  await invoke('open_release_page');
}
