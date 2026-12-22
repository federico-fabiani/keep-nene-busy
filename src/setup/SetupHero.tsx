import { Maximize2, MousePointer2, PartyPopper, Sparkles } from 'lucide-react';

const FEATURES = [
  {
    icon: MousePointer2,
    color: 'bg-bubble',
    title: 'Input sigillati',
    text: 'Mouse e tastiera fermi.',
  },
  {
    icon: Maximize2,
    color: 'bg-sun',
    title: 'Solo full screen',
    text: 'Niente desktop o finestre.',
  },
  {
    icon: Sparkles,
    color: 'bg-mint',
    title: 'Caos colorato',
    text: 'Ogni tocco è spettacolo.',
  },
];

export function SetupHero() {
  return (
    <section>
      <span className="inline-flex items-center gap-2 rounded-full border border-ink/15 bg-sun px-3 py-1.5 font-display text-xs font-extrabold tracking-wide uppercase">
        <PartyPopper className="size-3.5" strokeWidth={2.6} />
        Per piccole mani curiose
      </span>
      <h1 className="mt-5 font-display text-5xl leading-[0.98] font-extrabold tracking-tight xl:text-6xl">
        Blocca il PC.
        <span className="block text-coral-deep">Libera il caos.</span>
      </h1>
      <p className="mt-5 max-w-lg text-base leading-relaxed text-ink/70 sm:text-lg">
        Nene Busy sigilla mouse e tastiera, porta il gioco a schermo intero e trasforma ogni tocco in
        colori, forme e scie luminose. Tu scegli come uscire.
      </p>

      <ul className="mt-6 grid gap-3 sm:grid-cols-3">
        {FEATURES.map(({ icon: Icon, color, title, text }) => (
          <li key={title} className="flex flex-col items-start gap-2">
            <span
              className={`flex size-8 shrink-0 items-center justify-center rounded-xl border-2 border-ink ${color}`}
            >
              <Icon className="size-4" strokeWidth={2.6} />
            </span>
            <div className="min-w-0">
              <p className="font-display text-sm leading-tight font-extrabold">{title}</p>
              <p className="mt-1 text-xs leading-snug text-ink/70">{text}</p>
            </div>
          </li>
        ))}
      </ul>
    </section>
  );
}
