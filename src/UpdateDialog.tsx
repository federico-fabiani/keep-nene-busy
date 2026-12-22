import { useEffect, useState } from 'react';
import type { Update } from '@tauri-apps/plugin-updater';
import { relaunch } from '@tauri-apps/plugin-process';
import { ArrowDownToLine, Check, ExternalLink, RefreshCw, Sparkles, TriangleAlert } from 'lucide-react';
import { installUpdate, openReleasePage } from './update';

type Stage =
  | { kind: 'ready' }
  | { kind: 'installing'; percent: number | null }
  | { kind: 'restarting' }
  | { kind: 'error'; message: string };

interface UpdateDialogProps {
  update: Update;
  onClose: () => void;
}

function caughtMessage(caught: unknown): string {
  if (typeof caught === 'string') return caught;
  if (caught instanceof Error) return caught.message;
  return 'Errore sconosciuto durante l’aggiornamento.';
}

export function UpdateDialog({ update, onClose }: UpdateDialogProps) {
  const [stage, setStage] = useState<Stage>({ kind: 'ready' });
  const busy = stage.kind === 'installing' || stage.kind === 'restarting';

  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      if (event.key === 'Escape' && !busy) onClose();
    }
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [busy, onClose]);

  async function handleInstall() {
    setStage({ kind: 'installing', percent: null });
    try {
      await installUpdate(update, (percent) => setStage({ kind: 'installing', percent }));
      setStage({ kind: 'restarting' });
      await relaunch();
    } catch (caught) {
      setStage({ kind: 'error', message: caughtMessage(caught) });
    }
  }

  const notes = update.body?.trim();

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-ink/55 p-4 backdrop-blur-sm"
      role="presentation"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget && !busy) onClose();
      }}
    >
      <section
        role="dialog"
        aria-modal="true"
        aria-labelledby="update-title"
        className="w-full max-w-md rounded-3xl border-2 border-ink bg-paper p-6 shadow-pop"
      >
        <div className="flex items-start gap-4">
          <span className="flex size-12 shrink-0 items-center justify-center rounded-2xl border-2 border-ink bg-sun shadow-key">
            <Sparkles className="size-6" strokeWidth={2.6} />
          </span>
          <div className="min-w-0">
            <p className="font-display text-xs font-extrabold tracking-wide text-coral-deep uppercase">
              Aggiornamento disponibile
            </p>
            <h2 id="update-title" className="font-display text-2xl leading-tight font-extrabold">
              Nene Busy v{update.version} è pronto
            </h2>
            <p className="mt-1 text-sm leading-snug text-ink/70">
              Hai la v{update.currentVersion}. Installa la nuova versione e riavvia: pensiamo a tutto noi.
            </p>
          </div>
        </div>

        {stage.kind === 'ready' && (
          <>
            <div className="mt-5 max-h-40 overflow-y-auto rounded-2xl border border-ink/10 bg-cream px-4 py-3 text-sm leading-snug whitespace-pre-line text-ink/85">
              {notes || 'Miglioramenti, correzioni e piccole sorprese nuove.'}
            </div>
            <div className="mt-5 flex flex-col gap-2">
              <button
                type="button"
                onClick={handleInstall}
                className="flex w-full items-center justify-center gap-2 rounded-2xl border-2 border-ink bg-coral px-5 py-3 font-display text-lg font-extrabold shadow-pop-sm transition-transform duration-150 hover:-translate-y-0.5 focus-visible:outline-3 focus-visible:outline-offset-4 focus-visible:outline-grape active:translate-y-0.5"
              >
                <ArrowDownToLine className="size-5" strokeWidth={2.6} />
                Installa aggiornamento
              </button>
              <div className="flex items-center justify-between gap-3">
                <button
                  type="button"
                  onClick={onClose}
                  className="rounded-xl px-2 py-1.5 text-sm font-bold text-ink/70 underline-offset-2 hover:underline focus-visible:outline-3 focus-visible:outline-grape"
                >
                  Più tardi
                </button>
                <button
                  type="button"
                  onClick={() => void openReleasePage()}
                  className="flex items-center gap-1.5 rounded-xl px-2 py-1.5 text-sm font-bold text-ink/70 underline-offset-2 hover:underline focus-visible:outline-3 focus-visible:outline-grape"
                >
                  <ExternalLink className="size-4" strokeWidth={2.4} />
                  Scarica manualmente
                </button>
              </div>
            </div>
          </>
        )}

        {stage.kind === 'installing' && (
          <div className="mt-6">
            <div className="flex items-center justify-between text-sm font-extrabold">
              <span>{stage.percent === null ? 'Download in corso…' : 'Download in corso'}</span>
              <span>{stage.percent === null ? '' : `${stage.percent}%`}</span>
            </div>
            <div className="mt-2 h-4 overflow-hidden rounded-full border-2 border-ink bg-cream">
              <div
                className={`h-full rounded-full bg-mint transition-[width] duration-200 ${stage.percent === null ? 'w-1/3 animate-pulse' : ''}`}
                style={stage.percent === null ? undefined : { width: `${Math.max(4, stage.percent)}%` }}
              />
            </div>
            <p className="mt-3 text-sm leading-snug text-ink/70">
              Non chiudere l’app: al termine l’installazione parte da sola e Nene Busy si riapre aggiornato.
            </p>
          </div>
        )}

        {stage.kind === 'restarting' && (
          <div className="mt-6">
            <div className="flex items-center gap-2 rounded-2xl border-2 border-mint bg-mint/15 px-4 py-3 text-sm font-bold">
              <Check className="size-5 shrink-0 text-mint-deep" strokeWidth={2.8} />
              <span>Installazione completata. Riavvio di Nene Busy in corso…</span>
            </div>
            <button
              type="button"
              onClick={() => void relaunch()}
              className="mt-4 flex w-full items-center justify-center gap-2 rounded-2xl border-2 border-ink bg-sun px-5 py-3 font-display text-lg font-extrabold shadow-pop-sm"
            >
              <RefreshCw className="size-5" strokeWidth={2.6} />
              Riavvia ora
            </button>
          </div>
        )}

        {stage.kind === 'error' && (
          <>
            <div className="mt-5">
              <p
                role="alert"
                className="flex items-start gap-2 rounded-2xl border-2 border-coral bg-coral/10 px-4 py-3 text-sm leading-snug font-bold"
              >
                <TriangleAlert className="mt-0.5 size-4 shrink-0 text-coral-deep" strokeWidth={2.6} />
                <span>{stage.message}</span>
              </p>
              <p className="mt-3 text-sm leading-snug text-ink/70">
                Puoi riprovare oppure scaricare l’installer a mano dalla pagina delle release di GitHub.
              </p>
            </div>
            <div className="mt-5 flex flex-col gap-2">
              <button
                type="button"
                onClick={handleInstall}
                className="flex w-full items-center justify-center gap-2 rounded-2xl border-2 border-ink bg-coral px-5 py-3 font-display text-lg font-extrabold shadow-pop-sm"
              >
                <RefreshCw className="size-5" strokeWidth={2.6} />
                Riprova
              </button>
              <div className="flex items-center justify-between gap-3">
                <button
                  type="button"
                  onClick={onClose}
                  className="rounded-xl px-2 py-1.5 text-sm font-bold text-ink/70 underline-offset-2 hover:underline"
                >
                  Chiudi
                </button>
                <button
                  type="button"
                  onClick={() => void openReleasePage()}
                  className="flex items-center gap-1.5 rounded-xl px-2 py-1.5 text-sm font-bold text-ink/70 underline-offset-2 hover:underline"
                >
                  <ExternalLink className="size-4" strokeWidth={2.4} />
                  Apri la pagina delle release
                </button>
              </div>
            </div>
          </>
        )}
      </section>
    </div>
  );
}
