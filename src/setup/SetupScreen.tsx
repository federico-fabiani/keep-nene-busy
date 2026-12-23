import { useEffect, useState } from 'react';
import {
  AudioLines,
  Hand,
  Keyboard,
  KeyRound,
  Lock,
  Rocket,
  ShieldCheck,
  TriangleAlert,
} from 'lucide-react';
import { APP_VERSION } from '../config';
import {
  getAutostartSetting,
  getShortcutStatus,
  loadSmashDetectPreference,
  loadSoundReactionPreference,
  saveSmashDetectPreference,
  saveSoundReactionPreference,
  setAutostartSetting,
  setSmashDetection,
  type ShortcutStatus,
} from '../desktop';
import { ALT_LABEL, isLinux, isMac } from './chord';
import { ChordRecorder } from './ChordRecorder';
import { SetupHero } from './SetupHero';

interface SetupScreenProps {
  chord: string[] | null;
  error: string | null;
  onChordChange: (chord: string[]) => void;
  onLock: () => void;
}

function settingsMessage(error: unknown): string {
  if (typeof error === 'string') return error;
  if (error instanceof Error) return error.message;
  return 'Non è stato possibile salvare l’impostazione. Riprova.';
}

interface ToggleProps {
  label: string;
  checked: boolean;
  disabled?: boolean;
  onChange: () => void;
}

function Toggle({ label, checked, disabled, onChange }: ToggleProps) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      onClick={onChange}
      className={`relative inline-flex h-7 w-12 shrink-0 items-center rounded-full border-2 border-ink shadow-key transition-colors focus-visible:outline-3 focus-visible:outline-offset-2 focus-visible:outline-grape disabled:opacity-50 ${
        checked ? 'bg-mint' : 'bg-ink/10'
      }`}
    >
      <span
        className={`inline-block size-5 rounded-full border-2 border-ink bg-paper transition-transform ${
          checked ? 'translate-x-[22px]' : 'translate-x-[2px]'
        }`}
      />
    </button>
  );
}

export function SetupScreen({ chord, error, onChordChange, onLock }: SetupScreenProps) {
  const [autostart, setAutostart] = useState<boolean | null>(null);
  const [autostartBusy, setAutostartBusy] = useState(false);
  const [shortcut, setShortcut] = useState<ShortcutStatus | null>(null);
  const [smashDetect, setSmashDetect] = useState(loadSmashDetectPreference);
  const [smashBusy, setSmashBusy] = useState(false);
  const [soundReaction, setSoundReaction] = useState(loadSoundReactionPreference);
  const [settingsError, setSettingsError] = useState<string | null>(null);

  useEffect(() => {
    let stopped = false;
    void getAutostartSetting()
      .then((enabled) => {
        if (!stopped) setAutostart(enabled);
      })
      .catch((caught) => {
        if (stopped) return;
        setAutostart(false);
        setSettingsError(settingsMessage(caught));
      });
    void getShortcutStatus()
      .then((status) => {
        if (!stopped) setShortcut(status);
      })
      .catch(() => undefined);
    return () => {
      stopped = true;
    };
  }, []);

  useEffect(() => {
    if (!smashDetect) return;
    let cancelled = false;
    void setSmashDetection(true).catch((caught) => {
      if (cancelled) return;
      saveSmashDetectPreference(false);
      setSmashDetect(false);
      setSettingsError(settingsMessage(caught));
    });
    return () => {
      cancelled = true;
      void setSmashDetection(false).catch(() => undefined);
    };
  }, [smashDetect]);

  async function handleAutostartToggle() {
    if (autostart === null || autostartBusy) return;
    const next = !autostart;
    setSettingsError(null);
    setAutostartBusy(true);
    try {
      await setAutostartSetting(next);
      setAutostart(next);
    } catch (caught) {
      setSettingsError(settingsMessage(caught));
    } finally {
      setAutostartBusy(false);
    }
  }

  async function handleSmashToggle() {
    if (smashBusy) return;
    const next = !smashDetect;
    setSettingsError(null);
    setSmashBusy(true);
    try {
      await setSmashDetection(next);
      saveSmashDetectPreference(next);
      setSmashDetect(next);
    } catch (caught) {
      setSettingsError(settingsMessage(caught));
    } finally {
      setSmashBusy(false);
    }
  }

  const shortcutLabel = shortcut?.label ?? (isMac ? '⌘ + ⌥ + Shift + F12' : 'Ctrl + Alt + Shift + F12');
  const shortcutUnavailable = shortcut !== null && !shortcut.registered;

  function handleSoundToggle() {
    const next = !soundReaction;
    saveSoundReactionPreference(next);
    setSoundReaction(next);
  }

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

              <div className="mt-4 space-y-3 border-t-2 border-dashed border-ink/15 pt-4">
                <div className="flex items-start justify-between gap-3">
                  <div>
                    <p className="flex items-center gap-1.5 font-display text-sm font-extrabold">
                      <Rocket className="size-4 text-grape" strokeWidth={2.4} />
                      Avvio automatico
                    </p>
                    <p className="mt-0.5 text-[13px] leading-snug text-ink/70">
                      Parte in background all'accesso, senza aprire la finestra. Clicca l'icona
                      accanto all'orologio per bloccare al volo.
                    </p>
                  </div>
                  <Toggle
                    label="Avvio automatico"
                    checked={autostart ?? false}
                    disabled={autostart === null || autostartBusy}
                    onChange={() => void handleAutostartToggle()}
                  />
                </div>

                <div className="rounded-2xl bg-cream px-3.5 py-2.5 text-[13px] leading-snug font-semibold text-ink/80">
                  <p>
                    <Keyboard className="mr-1 inline size-3.5 align-[-2px]" strokeWidth={2.4} />
                    Scorciatoia globale:{' '}
                    <span className="font-display font-extrabold text-ink">{shortcutLabel}</span>
                  </p>
                  {shortcutUnavailable && (
                    <p className="mt-1 font-bold text-coral-deep">
                      Già usata da un'altra app: usa l'icona accanto all'orologio per bloccare.
                    </p>
                  )}
                </div>

                <div className="flex items-start justify-between gap-3">
                  <div>
                    <p className="flex items-center gap-1.5 font-display text-sm font-extrabold">
                      <AudioLines className="size-4 text-grape" strokeWidth={2.4} />
                      Reagisci ai suoni
                    </p>
                    <p className="mt-0.5 text-[13px] leading-snug text-ink/70">
                      Musica e voci in stanza fanno increspare lo sfondo. Il microfono si accende
                      solo durante il blocco e l'audio non viene registrato né salvato. Per ora
                      ascolta solo il microfono, non l'audio del PC.
                    </p>
                  </div>
                  <Toggle
                    label="Reagisci ai suoni"
                    checked={soundReaction}
                    onChange={handleSoundToggle}
                  />
                </div>

                <div className="flex items-start justify-between gap-3">
                  <div>
                    <p className="flex flex-wrap items-center gap-1.5 font-display text-sm font-extrabold">
                      <Hand className="size-4 text-coral-deep" strokeWidth={2.4} />
                      Rileva manata
                      <span className="rounded-full border border-ink bg-sun px-1.5 py-0.5 font-display text-[10px] leading-none font-extrabold uppercase">
                        Beta
                      </span>
                    </p>
                    <p className="mt-0.5 text-[13px] leading-snug text-ink/70">
                      Se qualcuno picchia forte sulla tastiera mentre Nene Busy è in background, il
                      blocco parte da solo. Non blocca i tasti e non registra cosa scrivi, ma essendo
                      in beta può sbagliare: attivala solo se ti serve.
                    </p>
                  </div>
                  <Toggle
                    label="Rileva manata (beta)"
                    checked={smashDetect}
                    disabled={smashBusy}
                    onChange={() => void handleSmashToggle()}
                  />
                </div>

                {settingsError && (
                  <p
                    role="alert"
                    className="flex items-start gap-2 rounded-2xl border-2 border-coral bg-coral/10 px-4 py-3 text-sm leading-snug font-bold"
                  >
                    <TriangleAlert className="mt-0.5 size-4 shrink-0 text-coral-deep" strokeWidth={2.6} />
                    <span>{settingsError}</span>
                  </p>
                )}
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
