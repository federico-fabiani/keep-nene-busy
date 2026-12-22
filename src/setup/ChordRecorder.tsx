import { useEffect, useRef, useState } from 'react';
import { CircleCheck, Lightbulb, TriangleAlert } from 'lucide-react';
import { Keycap } from './Keycap';
import {
  ALT_LABEL,
  buildChord,
  isModifierCode,
  keyLabel,
  orderedModifiers,
  validateChord,
} from './chord';

interface ChordRecorderProps {
  chord: string[] | null;
  onChordChange: (chord: string[]) => void;
}

interface Notice {
  tone: 'idle' | 'ok' | 'warn';
  text: string;
}

const TIP = `Suggerimento: due modificatori + un tasto (es. Ctrl + ${ALT_LABEL} + Q).`;
const PLACEHOLDER = '?';
const NOTICE_ICON = {
  idle: Lightbulb,
  ok: CircleCheck,
  warn: TriangleAlert,
};
const NOTICE_COLOR = {
  idle: 'text-ink/70',
  ok: 'text-ink',
  warn: 'text-ink',
};

export function ChordRecorder({ chord, onChordChange }: ChordRecorderProps) {
  const [held, setHeld] = useState<string[]>([]);
  const [notice, setNotice] = useState<Notice>({ tone: 'idle', text: TIP });
  const heldRef = useRef<Set<string>>(new Set());

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (isModifierCode(event.code)) {
        event.preventDefault();
        if (event.repeat) return;
        heldRef.current.add(event.code);
        setHeld(orderedModifiers(heldRef.current));
        setNotice({ tone: 'idle', text: TIP });
        return;
      }

      // Senza modificatori lascia funzionare Tab, Invio e Spazio sui pulsanti.
      if (heldRef.current.size === 0) return;
      event.preventDefault();
      if (event.repeat) return;

      const next = buildChord(heldRef.current, event.code);
      const problem = validateChord(next);
      if (problem) {
        setNotice({ tone: 'warn', text: problem });
        return;
      }

      heldRef.current.clear();
      setHeld([]);
      onChordChange(next);
      setNotice({ tone: 'ok', text: 'Fatto! Combinazione salvata. Ora puoi bloccare lo schermo.' });
    };

    const onKeyUp = (event: KeyboardEvent) => {
      if (!isModifierCode(event.code)) return;
      if (heldRef.current.delete(event.code)) {
        setHeld(orderedModifiers(heldRef.current));
      }
    };

    const onBlur = () => {
      heldRef.current.clear();
      setHeld([]);
    };

    window.addEventListener('keydown', onKeyDown, true);
    window.addEventListener('keyup', onKeyUp, true);
    window.addEventListener('blur', onBlur);
    return () => {
      window.removeEventListener('keydown', onKeyDown, true);
      window.removeEventListener('keyup', onKeyUp, true);
      window.removeEventListener('blur', onBlur);
    };
  }, [onChordChange]);

  const liveHeld = held.length > 0;
  const previewKeys = liveHeld
    ? [...held, PLACEHOLDER]
    : (chord ?? ['ControlLeft', 'AltLeft', PLACEHOLDER]);
  const NoticeIcon = NOTICE_ICON[notice.tone];
  const caption = liveHeld
    ? 'Continua… aggiungi un tasto finale.'
    : chord
      ? "Premi un'altra combinazione per cambiarla."
      : 'Premi i tasti ora: la registrazione è attiva.';

  return (
    <>
      <div
        className={`mt-4 rounded-3xl border-2 border-dashed px-4 py-4 text-center transition-colors ${
          notice.tone === 'warn' ? 'border-coral bg-coral/5' : 'border-ink/20 bg-cream'
        }`}
      >
        <div className="flex min-h-11 flex-wrap items-center justify-center gap-2">
          {previewKeys.map((code, index) => {
            const isPlaceholder = code === PLACEHOLDER;
            const tone = isPlaceholder
              ? 'ghost'
              : !liveHeld && chord !== null && index === previewKeys.length - 1
                ? 'accent'
                : 'default';
            return (
              <span key={code} className="contents">
                {index > 0 && (
                  <span className="font-display text-xl font-extrabold text-ink/55">+</span>
                )}
                <Keycap tone={tone}>{isPlaceholder ? PLACEHOLDER : keyLabel(code)}</Keycap>
              </span>
            );
          })}
        </div>
        <p className="mt-3 text-sm font-semibold text-ink/70">{caption}</p>
      </div>

      <p
        role="status"
        className={`mt-3 flex min-h-10 items-start gap-2 text-sm leading-snug font-semibold ${NOTICE_COLOR[notice.tone]}`}
      >
        <NoticeIcon
          className={`mt-0.5 size-4 shrink-0 ${notice.tone === 'warn' ? 'text-coral-deep' : notice.tone === 'ok' ? 'text-mint-deep' : 'text-grape'}`}
          strokeWidth={2.6}
        />
        <span>{notice.text}</span>
      </p>
    </>
  );
}
