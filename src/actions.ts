import { save } from '@tauri-apps/plugin-dialog';
import { openUrl } from '@tauri-apps/plugin-opener';
import { api, errorText } from './api';
import { useApp } from './store';

/** Everything the menu bar (Mac) and the keyboard shortcuts (all computers) can do.
 *  The ids match src-tauri/src/menu.rs. */
export const ACTIONS = [
  'new-chat', 'quick-ask', 'open-shared', 'add-own', 'export-chat', 'settings', 'about', 'whats-new', 'check-updates', 'website', 'report',
] as const;
export type Action = (typeof ACTIONS)[number];

export const SITE = 'https://mylocalheart.com/';
export const REPO = 'https://github.com/Git-Ganesh123/localheart';

export const isMac = typeof navigator !== 'undefined' && /Mac/i.test(navigator.userAgent);

/** "Alt+Space" as people see it on their keyboard. */
export function keyLabel(keys: string) {
  if (!isMac) return keys.replace(/\+/g, ' ');
  const signs: Record<string, string> = { Alt: '⌥', Shift: '⇧', Ctrl: '⌃' };
  return keys.split('+').map((k) => signs[k] ?? ` ${k}`).join('');
}

/** Shortcuts for Windows and Linux, which have no menu bar. On a Mac the menu bar owns them. */
const KEYS: Record<string, Action> = { n: 'new-chat', o: 'open-shared', s: 'export-chat', ',': 'settings' };

export function shortcut(e: KeyboardEvent): Action | null {
  if (isMac || !e.ctrlKey || e.altKey || e.metaKey || e.shiftKey) return null;
  return KEYS[e.key.toLowerCase()] ?? null;
}

/** Asks for a fresh update check and says what it found. */
export function checkUpdates() {
  const { say } = useApp.getState();
  say('Checking for updates…');
  const got = (e: Event) => {
    const v = (e as CustomEvent<string>).detail;
    say(v === 'error' ? 'Couldn’t check. Are you online?' : v ? `Version ${v} is ready. Use the pill at the top.` : 'You have the latest version.');
  };
  window.addEventListener('lh-checked', got, { once: true });
  window.dispatchEvent(new Event('lh-check'));
}

async function exportChat() {
  const { convId, screen, say } = useApp.getState();
  if (screen !== 'chat' || !convId) return say('Open a chat to save it.');
  try {
    const path = await save({
      title: 'Save chat',
      defaultPath: await api.chatFileName(convId),
      filters: [{ name: 'Markdown', extensions: ['md'] }],
    });
    if (!path) return;
    say(`Saved ${await api.exportChat(convId, path)}.`);
  } catch (e) {
    say(errorText(e));
  }
}

export function run(action: string) {
  const s = useApp.getState();
  // Before the first brain, only the links make sense.
  const onboarding = s.screen === 'welcome' || s.screen === 'scan';
  switch (action as Action) {
    case 'website': return void openUrl(SITE);
    case 'report': return void openUrl(`${REPO}/issues/new/choose`);
  }
  if (onboarding) return;
  switch (action as Action) {
    case 'new-chat':
      if (s.busy) return s.say('Wait for this answer to finish.');
      if (!s.models.some((m) => m.status === 'ready')) return s.go('pick');
      return void s.openConversation(null);
    case 'quick-ask': return void api.quickOpen();
    case 'open-shared': return useApp.setState({ sheet: 'import', panel: null });
    case 'add-own': return useApp.setState({ sheet: 'own', ownPath: null, panel: null });
    case 'export-chat': return void exportChat();
    case 'settings': return s.openSettings('general');
    case 'about':
    case 'whats-new': return s.openSettings('new');
    case 'check-updates': return checkUpdates();
  }
}
