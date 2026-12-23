import { useEffect, useRef, useState } from 'react';
import { Lock, TriangleAlert } from 'lucide-react';
import { loadSoundReactionPreference, onSoundFrame, setSoundReaction } from '../desktop';
import { onPlaygroundInput } from '../guard';
import { chordToText } from '../setup/chord';
import { createPlayground, type PlaygroundEngine } from './engine';

interface PlaygroundProps {
  chord: string[];
}

const INTRO_MAX_MS = 8000;

function soundErrorMessage(error: unknown): string {
  const detail =
    typeof error === 'string' ? error : error instanceof Error ? error.message : '';
  return detail
    ? `Reazione ai suoni non attiva: ${detail}`
    : 'Reazione ai suoni non attiva: microfono non disponibile.';
}

export function Playground({ chord }: PlaygroundProps) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const [introVisible, setIntroVisible] = useState(true);
  const [soundError, setSoundError] = useState<string | null>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const engine: PlaygroundEngine = createPlayground(canvas);

    let active = true;
    let unlisten: (() => void) | undefined;
    let stopSound: (() => void) | undefined;
    let introDone = false;
    const hideIntro = () => {
      if (introDone) return;
      introDone = true;
      setIntroVisible(false);
    };
    const introTimer = window.setTimeout(hideIntro, INTRO_MAX_MS);

    void onPlaygroundInput((batch) => {
      engine.push(batch);
      if (
        batch.moves.length > 0 ||
        batch.clicks.length > 0 ||
        batch.wheels.length > 0 ||
        batch.keys.length > 0
      ) {
        hideIntro();
      }
    }).then((stop) => {
      if (active) unlisten = stop;
      else stop();
    });

    const soundEnabled = loadSoundReactionPreference();
    if (soundEnabled) {
      void (async () => {
        try {
          const stopListening = await onSoundFrame((frame) => engine.pushSound(frame));
          if (!active) {
            stopListening();
            return;
          }
          stopSound = stopListening;
          await setSoundReaction(true);
          if (!active) {
            // Lo sblocco può arrivare mentre il microfono si sta ancora avviando.
            void setSoundReaction(false).catch(() => undefined);
          }
        } catch (caught) {
          stopSound?.();
          stopSound = undefined;
          if (!active) return;
          setSoundError(soundErrorMessage(caught));
          void setSoundReaction(false).catch(() => undefined);
        }
      })();
    }

    const blockContextMenu = (event: Event) => event.preventDefault();
    window.addEventListener('contextmenu', blockContextMenu);

    return () => {
      active = false;
      window.clearTimeout(introTimer);
      unlisten?.();
      stopSound?.();
      if (soundEnabled) void setSoundReaction(false).catch(() => undefined);
      window.removeEventListener('contextmenu', blockContextMenu);
      engine.destroy();
    };
  }, []);

  return (
    <div className="fixed inset-0 z-50 cursor-none overflow-hidden bg-night select-none">
      <canvas ref={canvasRef} className="block h-full w-full" aria-hidden="true" />

      <div className="pointer-events-none absolute inset-x-0 top-0 flex flex-col items-center gap-2 p-5">
        <p
          className={`flex items-center gap-2 rounded-full border-2 border-ink bg-paper/95 px-4 py-2 font-display text-sm font-extrabold text-ink shadow-key transition-all duration-500 sm:text-base ${
            introVisible ? 'translate-y-0 opacity-100' : '-translate-y-2 opacity-0'
          }`}
        >
          <img src="/favicon.svg" alt="" width={20} height={20} className="size-5 shrink-0" />
          Muovi e premi i tasti
        </p>
        {soundError && (
          <p
            role="alert"
            className="flex max-w-[min(92vw,430px)] items-start gap-2 rounded-2xl border-2 border-coral bg-paper/95 px-4 py-2.5 text-[13px] leading-snug font-bold text-ink shadow-key sm:text-sm"
          >
            <TriangleAlert className="mt-0.5 size-4 shrink-0 text-coral-deep" strokeWidth={2.6} />
            <span>{soundError}</span>
          </p>
        )}
      </div>

      <div className="pointer-events-none absolute inset-x-0 bottom-0 flex justify-center p-4 sm:p-5">
        <p className="flex flex-wrap items-center justify-center gap-x-2 gap-y-1 rounded-full border-2 border-paper/20 bg-night/85 px-4 py-2 text-center text-[13px] font-semibold text-paper/85 backdrop-blur-sm sm:text-sm">
          <span className="inline-flex items-center gap-1.5">
            <Lock className="size-4" strokeWidth={2.6} />
            Per uscire:
          </span>
          <span className="font-extrabold text-paper">{chordToText(chord)}</span>
        </p>
      </div>
    </div>
  );
}
