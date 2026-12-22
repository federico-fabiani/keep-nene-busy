import type { ReactNode } from 'react';

interface KeycapProps {
  children: ReactNode;
  tone?: 'default' | 'accent' | 'ghost';
}

const TONES: Record<NonNullable<KeycapProps['tone']>, string> = {
  default: 'border-ink bg-paper text-ink shadow-key',
  accent: 'border-ink bg-sun text-ink shadow-key',
  ghost: 'border-dashed border-ink/55 bg-ink/5 text-ink/70',
};

export function Keycap({ children, tone = 'default' }: KeycapProps) {
  return (
    <kbd
      className={`inline-flex h-11 min-w-11 items-center justify-center rounded-xl border-2 px-3 font-display text-lg leading-none font-extrabold ${TONES[tone]}`}
    >
      {children}
    </kbd>
  );
}
