import { useEffect, useRef, useState } from 'react';
import { Lock } from 'lucide-react';
import { onPlaygroundInput } from '../guard';
import { chordToText } from '../setup/chord';
import { createPlayground, type PlaygroundEngine } from './engine';

interface PlaygroundProps {
  chord: string[];
}

const INTRO_MAX_MS = 8000;

export function Playground({ chord }: PlaygroundProps) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const [introVisible, setIntroVisible] = useState(true);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const engine: PlaygroundEngine = createPlayground(canvas);

    let active = true;
    let unlisten: (() => void) | undefined;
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

    const blockContextMenu = (event: Event) => event.preventDefault();
    window.addEventListener('contextmenu', blockContextMenu);

    return () => {
      active = false;
      window.clearTimeout(introTimer);
      unlisten?.();
      window.removeEventListener('contextmenu', blockContextMenu);
      engine.destroy();
    };
  }, []);

  return (
    <div className="fixed inset-0 z-50 cursor-none overflow-hidden bg-night select-none">
      <canvas ref={canvasRef} className="block h-full w-full" aria-hidden="true" />

      <div
        className={`pointer-events-none absolute inset-x-0 top-0 flex justify-center p-5 transition-all duration-500 ${
          introVisible ? 'translate-y-0 opacity-100' : '-translate-y-2 opacity-0'
        }`}
      >
        <p className="flex items-center gap-2 rounded-full border-2 border-ink bg-paper/95 px-4 py-2 font-display text-sm font-extrabold text-ink shadow-key sm:text-base">
          <img src="/favicon.svg" alt="" width={20} height={20} className="size-5 shrink-0" />
          Muovi e premi i tasti
        </p>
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
