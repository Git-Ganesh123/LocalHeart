import type { Hardware, Offer } from '../api';

export const FIT = { great: 'Runs great', ok: 'Runs okay', big: 'Too big for this computer' };

/** People read about 4 words a second. */
const speed = (wps: number) =>
  wps >= 40 ? 'Very fast replies' : wps >= 20 ? 'Fast replies' : wps >= 8 ? 'Writes faster than you read' : 'Writes at reading speed';

/** What to expect from this brain on this computer: its speed, then its memory. */
export function fitLines(o: Pick<Offer, 'fit' | 'needGb' | 'wordsPerSec'>, hw: Hardware | null) {
  const need = o.needGb.toFixed(1);
  if (o.fit === 'big') return [`Needs ${need} GB of memory`, hw && `AI can safely use ${hw.budgetGb.toFixed(1)} GB here`];
  const snug = o.fit === 'ok' && !!hw && o.needGb > 0.8 * hw.budgetGb;
  return [
    speed(o.wordsPerSec),
    `Uses ${need}${hw ? ` of your ${Math.round(hw.ramGb)}` : ''} GB memory`,
    snug && 'Close heavy apps first',
  ];
}

export function Fit({ o, hw }: { o: Offer; hw: Hardware | null }) {
  return (
    <span className={`fit ${o.fit}`}>
      <i />
      <span>{FIT[o.fit]}{fitLines(o, hw).map((t) => t && <small key={t}>{t}</small>)}</span>
    </span>
  );
}
