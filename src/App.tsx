import { useCallback, useEffect, useState } from 'react';
import type { Update } from '@tauri-apps/plugin-updater';
import { lockScreen, onUnlocked } from './guard';
import { Playground } from './playground/Playground';
import { SetupScreen } from './setup/SetupScreen';
import { loadChord, saveChord } from './setup/chord';
import { UpdateDialog } from './UpdateDialog';
import { checkForUpdateOnce } from './update';

type Phase = 'setup' | 'arming' | 'locked';

function errorMessage(error: unknown): string {
  if (typeof error === 'string') return error;
  if (error instanceof Error) return error.message;
  return 'Non è stato possibile attivare il blocco. Riprova.';
}

export function App() {
  const [phase, setPhase] = useState<Phase>('setup');
  const [chord, setChord] = useState<string[] | null>(() => loadChord());
  const [error, setError] = useState<string | null>(null);
  const [update, setUpdate] = useState<Update | null>(null);

  useEffect(() => {
    let stopped = false;
    void checkForUpdateOnce().then((available) => {
      if (!stopped && available) setUpdate(available);
    });
    return () => {
      stopped = true;
    };
  }, []);

  useEffect(() => {
    let stopped = false;
    let stopListening: (() => void) | undefined;
    void onUnlocked(() => {
      if (stopped) return;
      setError(null);
      setPhase('setup');
    }).then((stop) => {
      if (stopped) stop();
      else stopListening = stop;
    });
    return () => {
      stopped = true;
      stopListening?.();
    };
  }, []);

  const handleChordChange = useCallback((next: string[]) => {
    setChord(next);
    setError(null);
    saveChord(next);
  }, []);

  async function handleLock() {
    if (!chord) return;
    setError(null);
    setPhase('arming');
    try {
      await lockScreen(chord);
      setPhase((current) => (current === 'arming' ? 'locked' : current));
    } catch (caught) {
      setError(errorMessage(caught));
      setPhase((current) => (current === 'arming' ? 'setup' : current));
    }
  }

  if (phase === 'setup') {
    return (
      <>
        <SetupScreen
          chord={chord}
          error={error}
          onChordChange={handleChordChange}
          onLock={handleLock}
        />
        {update && <UpdateDialog update={update} onClose={() => setUpdate(null)} />}
      </>
    );
  }

  return <Playground chord={chord ?? []} />;
}
