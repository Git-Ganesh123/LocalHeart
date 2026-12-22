import type { LocalModel, Offer } from './api';

/** How current a brain is. Three dates mean different things, so each is named:
 *  what it knows up to (only when its makers say), when it came out, and, for
 *  one found by search, when it was put online. */
export interface Age {
  text: string;
  /** Recent: under a year. Ageing: one to two. Outdated: over two. */
  word: 'Recent' | 'Ageing' | 'Outdated' | null;
  tone: 'new' | 'mid' | 'old' | 'none';
  detail: string;
}

const month = (ym: string, style: 'short' | 'long') => {
  const [y, m] = ym.split('-').map(Number);
  return new Date(y, m - 1, 15).toLocaleDateString('en', { month: style, year: 'numeric' });
};

export function ageOf(d: { released?: string | null; knows?: string | null; curated: boolean }, now = new Date()): Age {
  const from = d.knows ?? d.released;
  if (!from || !/^20\d\d-(0[1-9]|1[0-2])$/.test(from)) {
    return { text: 'Age unknown', word: null, tone: 'none', detail: 'No date listed, so its news may be old.' };
  }
  const [y, m] = from.split('-').map(Number);
  const months = (now.getFullYear() - y) * 12 + now.getMonth() + 1 - m;
  const [word, tone] = months >= 24 ? (['Outdated', 'old'] as const) : months >= 12 ? (['Ageing', 'mid'] as const) : (['Recent', 'new'] as const);
  if (d.knows) {
    return { text: `Knows up to ${month(from, 'short')}`, word, tone, detail: `up to ${month(from, 'long')}, say its makers. Nothing newer.` };
  }
  if (d.curated) {
    return { text: `Released ${month(from, 'short')}`, word, tone, detail: `released ${month(from, 'long')}. Its makers don't say how recent its knowledge is, but it's older than that.` };
  }
  return { text: `Online since ${month(from, 'short')}`, word, tone, detail: `put online ${month(from, 'long')}. What it knows is older than that.` };
}

/** The same for a brain you have. */
export function ageOfMine(m: LocalModel, offers: Offer[]): Age {
  const o = offers.find((x) => (m.catalogId ? x.id === m.catalogId : x.curated && x.repo === m.repo));
  return ageOf(o ?? { released: m.released, curated: false });
}
