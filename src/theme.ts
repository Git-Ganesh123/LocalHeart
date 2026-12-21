import { getCurrentWindow } from '@tauri-apps/api/window';

/** How LocalHeart looks. Dark is the original Night and Ember look. Auto follows the computer. */
export type Theme = 'auto' | 'dark' | 'light' | 'space';
export const THEMES: [Theme, string][] = [['auto', 'Auto'], ['dark', 'Dark'], ['light', 'Light'], ['space', 'Space']];

const KEY = 'lh-theme';
const media = typeof matchMedia === 'function' ? matchMedia('(prefers-color-scheme: light)') : null;

export function savedTheme(): Theme {
  const t = localStorage.getItem(KEY);
  return THEMES.some(([id]) => id === t) ? (t as Theme) : 'dark';
}

/** The look actually drawn: Auto becomes Dark or Light. */
export function resolve(t: Theme): Exclude<Theme, 'auto'> {
  return t === 'auto' ? (media?.matches ? 'light' : 'dark') : t;
}

function paint(t: Theme) {
  const look = resolve(t);
  const html = document.documentElement;
  if (look === 'dark') html.removeAttribute('data-theme');
  else html.setAttribute('data-theme', look);
  // The window's title bar follows along (Mac and Windows). Harmless if unavailable.
  try { getCurrentWindow().setTheme(look === 'light' ? 'light' : 'dark').catch(() => {}); } catch { /* not in the app */ }
}

export function setTheme(t: Theme) {
  localStorage.setItem(KEY, t);
  paint(t);
}

/** Draws the saved look again, in case another window changed it. */
export const refreshTheme = () => paint(savedTheme());

/** Call once, before the first paint, so there's no flash of the wrong look. */
export function startTheme() {
  paint(savedTheme());
  media?.addEventListener('change', () => savedTheme() === 'auto' && paint('auto'));
}
