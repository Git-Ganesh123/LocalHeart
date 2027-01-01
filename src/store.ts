import { create } from 'zustand';
import {
  api, errorText,
  type Conversation, type Hardware, type LocalModel, type Looked, type Offer, type Progress, type Settings, type Tune, type WebLeft,
} from './api';

export type Screen = 'welcome' | 'scan' | 'pick' | 'download' | 'chat' | 'learn' | 'settings';
export type SettingsTab = 'general' | 'new';

export interface Turn {
  role: 'user' | 'assistant';
  text: string;
  meta?: string | null;
  help?: boolean;
  web?: Looked | null;
}

interface State {
  screen: Screen;
  hardware: Hardware | null;
  settings: Settings | null;
  offers: Offer[];
  models: LocalModel[];
  progress: Record<string, Progress>;
  activeId: string | null; // model used for chat
  downloadingId: string | null; // model shown on the download screen
  conversations: Conversation[];
  convId: string | null;
  turns: Turn[];
  busy: false | 'searching' | 'engine' | 'waking' | 'thinking' | 'streaming';
  engineProgress: number;
  stream: string;
  error: string | null;
  panel: null | 'tune' | 'history' | 'teach';
  toast: string | null;
  settingsTab: SettingsTab;
  /** A sheet opened from the menu, over any screen. */
  sheet: null | 'import' | 'web' | 'own';
  /** A model file dropped on the window, for the 'own' sheet. */
  ownPath: string | null;
  /** How far along moving brains to another folder is, 0 to 1. */
  moving: number | null;
  /** Searches left on their own key, or null when it isn't known. */
  webLeft: WebLeft | null;
  /** The key was refused. */
  webBad: boolean;
  /** The first-time tour is waiting to be shown in chat. */
  tour: boolean;

  go: (s: Screen) => void;
  boot: () => Promise<void>;
  refresh: () => Promise<void>;
  say: (t: string) => void;
  openSettings: (tab?: SettingsTab) => void;
  getModel: (o: Offer, accepted: boolean) => Promise<void>;
  useModel: (id: string) => void;
  startTour: () => void;
  endTour: () => void;
  send: (text: string, retry?: boolean) => Promise<void>;
  retry: () => void;
  /** Asks what is left on the search key. Between asks, it counts down by itself. */
  checkLeft: (after?: Looked) => Promise<void>;
  openConversation: (id: string | null) => Promise<void>;
  saveTune: (t: Tune) => Promise<void>;
}

/** Kept until the tour is finished or skipped, so closing the app during the first download doesn't lose it. */
const TOUR = 'lh-tour';

/** When the searches left were last asked for. */
let leftAt = 0;

export const useApp = create<State>((set, get) => ({
  screen: 'welcome',
  hardware: null,
  settings: null,
  offers: [],
  models: [],
  progress: {},
  activeId: null,
  downloadingId: null,
  conversations: [],
  convId: null,
  turns: [],
  busy: false,
  engineProgress: 0,
  stream: '',
  error: null,
  panel: null,
  toast: null,
  settingsTab: 'general',
  sheet: null,
  ownPath: null,
  moving: null,
  webLeft: null,
  webBad: false,
  tour: !!localStorage.getItem(TOUR),

  go: (screen) => set({ screen, error: null, panel: null }),

  say: (toast) => {
    set({ toast });
    setTimeout(() => get().toast === toast && set({ toast: null }), Math.max(3200, toast.length * 70));
  },

  openSettings: (settingsTab = 'general') => set({ screen: 'settings', settingsTab, panel: null, error: null }),

  boot: async () => {
    await get().refresh();
    api.onProgress((p) => {
      set((s) => ({ progress: { ...s.progress, [p.id]: p } }));
      if (p.status !== 'downloading' && p.status !== 'verifying') {
        api.models().then((models) => set({ models }));
        if (p.message) get().say(p.message);
      }
    });
    api.onGuard((msg) => get().say(msg));
    api.onQuickContinue(async (conv) => {
      const { screen, models, busy } = get();
      if (screen === 'welcome' || screen === 'scan') return;
      if (!conv) return void (models.some((m) => m.status === 'ready') || get().go('pick'));
      set({ conversations: await api.conversations() });
      if (busy) get().say('Saved in Past chats.');
      else await get().openConversation(conv);
    });
    if (!get().hardware) api.hardware().then((hardware) => set({ hardware })).catch(() => {});
    const { settings, models } = get();
    if (settings?.crashed) get().say('Your computer stopped suddenly last time. Safe mode is now on, so the AI uses the processor only. You can change it in Tune.');
    const ready = models.find((m) => m.status === 'ready');
    // Only for new people: anyone already set up doesn't get it after an update.
    if (settings && !settings.onboarded) {
      localStorage.setItem(TOUR, '1');
      set({ tour: true });
    }
    if (settings?.onboarded) set(ready ? { screen: 'chat', activeId: ready.id } : { screen: 'pick' });
  },

  refresh: async () => {
    const [settings, offers, models, conversations] = await Promise.all([
      api.settings(), api.catalog(), api.models(), api.conversations(),
    ]);
    set({ settings, offers, models, conversations });
    const { activeId } = get();
    const usable = models.filter((m) => m.status === 'ready' && (!settings.family || m.family));
    if (!activeId || !usable.some((m) => m.id === activeId)) set({ activeId: usable[0]?.id ?? null });
  },

  getModel: async (o, accepted) => {
    try {
      const m = await api.download(o, accepted);
      await api.setOnboarded();
      set((s) => ({ downloadingId: m.id, screen: 'download', models: [m, ...s.models.filter((x) => x.id !== m.id)] }));
    } catch (e) {
      get().say(errorText(e));
    }
  },

  useModel: (id) => {
    set({ activeId: id, screen: 'chat', panel: null });
  },

  startTour: () => set({ tour: true, screen: 'chat', panel: null, sheet: null, error: null }),

  endTour: () => {
    localStorage.removeItem(TOUR);
    set({ tour: false });
  },

  openConversation: async (id) => {
    if (get().busy) return;
    if (!id) {
      set({ convId: null, turns: [], panel: null, screen: 'chat', error: null });
      return;
    }
    const msgs = await api.messages(id);
    const conv = get().conversations.find((c) => c.id === id);
    const { models } = get();
    set({
      convId: id,
      screen: 'chat',
      panel: null,
      error: null,
      turns: msgs.map((m) => ({ role: m.role, text: m.content, meta: m.meta, help: m.meta === 'help', web: m.web })),
      activeId: models.some((m) => m.id === conv?.modelId && m.status === 'ready') ? conv!.modelId : get().activeId,
    });
  },

  checkLeft: async (after) => {
    const { settings, webLeft } = get();
    const own = settings?.web.own;
    if (!settings?.web.on || !own || settings.offline || settings.family) return set({ webLeft: null, webBad: false });
    // Services limit how often they can be asked, so one good search just takes one off.
    if (after && after.by === own && webLeft && !webLeft.counted && webLeft.left > 0 && Date.now() - leftAt < 120_000)
      return set({ webLeft: { ...webLeft, left: webLeft.left - 1 } });
    if (!after && webLeft && !webLeft.counted && Date.now() - leftAt < 15_000) return;
    leftAt = Date.now();
    try {
      const left = await api.webLeft();
      // No answer this time: keep the last count, which is about right.
      if (get().settings?.web.own === own) set((s) => ({ webLeft: left ?? s.webLeft, webBad: false }));
    } catch {
      set({ webLeft: null, webBad: true });
    }
  },

  retry: () => {
    const { turns, busy } = get();
    const last = turns[turns.length - 1];
    if (busy || !last || last.role !== 'user') return;
    set({ turns: turns.slice(0, -1), error: null });
    get().send(last.text, true);
  },

  send: async (text, retry = false) => {
    const { activeId, convId, busy } = get();
    text = text.trim();
    if (!text || busy || !activeId) return;
    set((s) => ({ turns: [...s.turns, { role: 'user', text }], busy: 'thinking', stream: '', error: null }));
    let reply = '';
    let web: Looked | null = null;
    const today = new Date().toLocaleDateString('en-GB', { day: 'numeric', month: 'long', year: 'numeric' });
    try {
      const id = await api.send({ conversationId: convId, modelId: activeId, text, retry, today }, (e) => {
        switch (e.kind) {
          case 'started':
            set({ convId: e.conversationId });
            break;
          case 'phase':
            set({ busy: e.phase, engineProgress: e.progress ?? 0 });
            break;
          case 'web':
            web = e.web;
            get().checkLeft(e.web);
            break;
          case 'token':
            reply += e.text;
            set({ busy: 'streaming', stream: reply });
            break;
          case 'replace':
            reply = e.text;
            set({ stream: reply });
            break;
          case 'help':
            set((s) => ({ turns: [...s.turns, { role: 'assistant', text: '', help: true }] }));
            break;
          case 'done':
            set((s) => ({ turns: [...s.turns, { role: 'assistant', text: reply.trim(), meta: e.meta, web }] }));
            break;
        }
      });
      set({ convId: id });
    } catch (e) {
      if (reply) set((s) => ({ turns: [...s.turns, { role: 'assistant', text: reply.trim(), web }] }));
      set({ error: errorText(e) });
    } finally {
      set({ busy: false, stream: '' });
      api.conversations().then((conversations) => set({ conversations }));
      api.settings().then((settings) => set({ settings }));
    }
  },

  saveTune: async (tune) => {
    const prev = get().settings;
    if (!prev) return;
    set({ settings: { ...prev, tune } });
    try {
      await api.setTune(tune);
      const [settings, offers] = await Promise.all([api.settings(), api.catalog()]);
      set({ settings, offers });
    } catch (e) {
      set({ settings: prev });
      get().say(errorText(e));
    }
  },
}));
