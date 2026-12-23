import type { LocalModel, Offer } from './api';

/** How current a brain is. Three dates mean different things, so each is named:
 *  what it knows up to (only when its makers say), when it came out, and, for
 *  one found by search, when it was put online. */
export interface Age {
  text: string;
  detail: string;
  /** A year old or more, or no date: worth offering a web search. Never said as a verdict. */
  old: boolean;
}

const month = (ym: string, style: 'short' | 'long') => {
  const [y, m] = ym.split('-').map(Number);
  return new Date(y, m - 1, 15).toLocaleDateString('en', { month: style, year: 'numeric' });
};

export function ageOf(d: { released?: string | null; knows?: string | null; curated: boolean }, now = new Date()): Age {
  const from = d.knows ?? d.released;
  if (!from || !/^20\d\d-(0[1-9]|1[0-2])$/.test(from)) {
    return { text: 'No date listed', old: true, detail: 'No date listed' };
  }
  const [y, m] = from.split('-').map(Number);
  const old = (now.getFullYear() - y) * 12 + now.getMonth() + 1 - m >= 12;
  if (d.knows) {
    return { text: `Knows up to ${month(from, 'short')}`, old, detail: `Up to ${month(from, 'long')}` };
  }
  if (d.curated) {
    return { text: `Released ${month(from, 'short')}`, old, detail: `Up to some time before ${month(from, 'long')}, when it was released` };
  }
  return { text: `Online since ${month(from, 'short')}`, old, detail: `Up to some time before ${month(from, 'long')}, when it was put online` };
}

/** The same for a brain you have. */
export function ageOfMine(m: LocalModel, offers: Offer[]): Age {
  const o = offers.find((x) => (m.catalogId ? x.id === m.catalogId : x.curated && x.repo === m.repo));
  return ageOf(o ?? { released: m.released, curated: false });
}
