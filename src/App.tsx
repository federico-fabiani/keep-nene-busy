import { useCallback, useEffect, useRef, useState } from 'react';
import type { Update } from '@tauri-apps/plugin-updater';
import { takeLockRequest } from './desktop';
import { lockScreen, onLockRequested, onUnlocked } from './guard';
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
  const phaseRef = useRef<Phase>('setup');
  const [chord, setChord] = useState<string[] | null>(() => loadChord());
  const [error, setError] = useState<string | null>(null);
  const [update, setUpdate] = useState<Update | null>(null);

  const changePhase = useCallback((next: Phase) => {
    phaseRef.current = next;
    setPhase(next);
  }, []);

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
      changePhase('setup');
    }).then((stop) => {
      if (stopped) stop();
      else stopListening = stop;
    });
    return () => {
      stopped = true;
      stopListening?.();
    };
  }, [changePhase]);

  const handleChordChange = useCallback((next: string[]) => {
    setChord(next);
    setError(null);
    saveChord(next);
  }, []);

  const handleLock = useCallback(async () => {
    if (!chord || phaseRef.current !== 'setup') return;
    const phaseNow = () => phaseRef.current;
    setError(null);
    changePhase('arming');
    try {
      await lockScreen(chord);
      if (phaseNow() === 'arming') changePhase('locked');
    } catch (caught) {
      setError(errorMessage(caught));
      if (phaseNow() === 'arming') changePhase('setup');
    }
  }, [chord, changePhase]);

  useEffect(() => {
    let stopped = false;
    let stopListening: (() => void) | undefined;
    void onLockRequested(() => {
      if (stopped) return;
      void handleLock();
    }).then((stop) => {
      if (stopped) stop();
      else stopListening = stop;
    });
    // Il backend ricorda anche una richiesta partita prima che il frontend fosse pronto.
    void takeLockRequest()
      .then((pending) => {
        if (!stopped && pending) void handleLock();
      })
      .catch(() => undefined);
    return () => {
      stopped = true;
      stopListening?.();
    };
  }, [handleLock]);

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
