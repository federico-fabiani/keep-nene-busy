import { Keyboard, KeyRound, Lock, ShieldCheck, TriangleAlert } from 'lucide-react';
import { APP_VERSION } from '../config';
import { ALT_LABEL, isLinux, isMac } from './chord';
import { ChordRecorder } from './ChordRecorder';
import { SetupHero } from './SetupHero';

interface SetupScreenProps {
  chord: string[] | null;
  error: string | null;
  onChordChange: (chord: string[]) => void;
  onLock: () => void;
}

export function SetupScreen({ chord, error, onChordChange, onLock }: SetupScreenProps) {
  return (
    <div className="relative min-h-screen bg-cream">
      <div aria-hidden className="pointer-events-none absolute inset-0 overflow-hidden">
        <div className="absolute -top-24 -left-24 size-72 rounded-full bg-sun/70 blur-2xl" />
        <div className="absolute top-1/3 -right-24 size-80 rounded-full bg-bubble/50 blur-3xl" />
        <div className="absolute -bottom-24 left-1/3 size-72 rounded-full bg-mint/30 blur-3xl" />
        <div className="absolute bottom-24 left-8 hidden h-12 w-3 -rotate-12 rounded-full border-2 border-ink bg-coral min-[1100px]:block" />
        <div className="absolute top-1/2 left-4 hidden size-5 rounded-full border-2 border-ink bg-sun min-[1100px]:block" />
        <div className="absolute top-20 left-1/2 hidden size-4 rounded-full bg-coral lg:block" />
      </div>

      <div className="relative mx-auto flex min-h-screen w-full max-w-6xl flex-col px-5 py-5 sm:px-8 lg:px-10">
        <header className="flex items-center justify-between gap-4">
          <div className="flex items-center gap-3">
            <img src="/favicon.svg" alt="" width={44} height={44} className="size-11 shrink-0" />
            <div className="leading-none">
              <p className="font-display text-xl font-extrabold tracking-tight">Nene Busy</p>
              <p className="mt-1 text-xs font-bold text-ink/70">gioco a prova di piccole mani</p>
            </div>
          </div>
          <span className="hidden items-center gap-2 rounded-full border border-ink/15 bg-paper px-3 py-1.5 font-display text-xs font-extrabold text-ink/80 uppercase sm:inline-flex">
            <ShieldCheck className="size-4 text-mint-deep" strokeWidth={2.6} />
            Modalità anti-disastro
          </span>
        </header>

        <main className="grid flex-1 items-center gap-8 py-6 lg:grid-cols-[0.9fr_1.1fr] lg:gap-12">
          <SetupHero />

          <section className="relative">
            <span className="absolute -top-3 right-5 z-10 rotate-3 rounded-full border-2 border-ink bg-mint px-3 py-1 font-display text-xs font-extrabold uppercase shadow-key">
              Zero danni
            </span>
            <div className="rounded-3xl border-2 border-ink bg-paper p-5 shadow-pop sm:p-6">
              <div className="flex items-start gap-3">
                <span className="flex size-10 shrink-0 items-center justify-center rounded-2xl border-2 border-ink bg-sun shadow-key">
                  <KeyRound className="size-5" strokeWidth={2.6} />
                </span>
                <div>
                  <h2 className="font-display text-2xl leading-tight font-extrabold">
                    Scegli la via d'uscita
                  </h2>
                  <p className="mt-1 text-sm leading-snug text-ink/70">
                    Tieni premuti almeno due modificatori, poi premi un tasto.
                  </p>
                </div>
              </div>

              <ChordRecorder chord={chord} onChordChange={onChordChange} />

              <button
                type="button"
                onClick={onLock}
                disabled={chord === null}
                className="mt-4 flex w-full items-center justify-center gap-2 rounded-2xl border-2 border-ink bg-coral px-5 py-3.5 font-display text-xl font-extrabold text-ink shadow-pop-sm transition-transform duration-150 hover:-translate-y-0.5 focus-visible:outline-3 focus-visible:outline-offset-4 focus-visible:outline-grape active:translate-y-0.5 disabled:border-ink/25 disabled:bg-ink/10 disabled:text-ink/55 disabled:shadow-none disabled:hover:translate-y-0"
              >
                <Lock className="size-5" strokeWidth={2.6} />
                Blocca lo schermo
              </button>

              {error && (
                <p
                  role="alert"
                  className="mt-3 flex items-start gap-2 rounded-2xl border-2 border-coral bg-coral/10 px-4 py-3 text-sm leading-snug font-bold"
                >
                  <TriangleAlert className="mt-0.5 size-4 shrink-0 text-coral-deep" strokeWidth={2.6} />
                  <span>{error}</span>
                </p>
              )}

              <div className="mt-4 rounded-2xl bg-sun/30 px-4 py-3 text-sm leading-snug">
                <p className="flex flex-wrap items-center gap-x-2 gap-y-1">
                  <Keyboard className="size-4 shrink-0 text-ink/80" strokeWidth={2.4} />
                  <span className="font-extrabold">Uscita di emergenza:</span>
                  <span className="font-display font-extrabold">
                    Ctrl + {ALT_LABEL} + Shift + Esc
                  </span>
                </p>
                <p className="mt-1.5 text-[13px] leading-snug text-ink/75">
                  {isMac
                    ? 'Tasto di accensione, Touch ID e gesture di macOS restano a macOS.'
                    : isLinux
                      ? 'Su Linux serve una sessione Xorg (X11): Wayland non permette il blocco globale.'
                      : 'Ctrl+Alt+Canc e il tasto di accensione restano a Windows.'}
                </p>
              </div>
            </div>
          </section>
        </main>

        <footer className="flex flex-col gap-1 pt-2 text-xs font-semibold text-ink/70 sm:flex-row sm:items-center sm:justify-between">
          <span>Nene Busy v{APP_VERSION} · tutto in locale, nessun dato esce dal PC.</span>
          <span>Premi la combinazione di sblocco per tornare qui.</span>
        </footer>
      </div>
    </div>
  );
}
