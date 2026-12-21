import { create } from 'zustand';
import { Sentences } from '../scripts/speech.mjs';
import { api, errorText, type VoicePart, type VoiceStatus } from './api';
import { useApp } from './store';

/** Four of the voice's ten speakers, by the names people see. */
export const VOICES: [number, string][] = [[0, 'Ivy'], [2, 'Wren'], [6, 'Leo'], [8, 'Finn']];
/** When answers are read aloud on their own. */
export type Aloud = 'talk' | 'always' | 'never';

const saved = {
  aloud: () => (['always', 'never'].find((a) => a === localStorage.getItem('lh-aloud')) ?? 'talk') as Aloud,
  voice: () => {
    const v = Number(localStorage.getItem('lh-voice') ?? 0);
    return VOICES.some(([id]) => id === v) ? v : 0;
  },
};

export const WAVE = 56;

interface VoiceState {
  status: VoiceStatus | null;
  mic: 'off' | 'opening' | 'on' | 'writing';
  /** Loudness lately, newest last, 0 to 1. */
  wave: number[];
  /** Which answer is being read: its place in the chat, or 'sample' in Settings. */
  speaking: number | 'sample' | null;
  /** The download sheet: what it was opened for. */
  sheet: null | 'talk' | 'hear';
  /** Download progress, 0 to 1. */
  getting: number | null;
  problem: string;
  aloud: Aloud;
  voice: number;

  check: () => Promise<VoiceStatus | null>;
  get: () => Promise<void>;
  remove: () => Promise<void>;
  /** Opens the microphone. `onText` gets what was said. */
  listen: (onText: (text: string) => void) => Promise<void>;
  finish: () => Promise<void>;
  cancel: () => void;
  read: (key: number | 'sample', text: string) => Promise<void>;
  hush: () => void;
  setAloud: (a: Aloud) => void;
  setVoice: (v: number) => void;
}

const quietWave = () => Array<number>(WAVE).fill(0);
const say = (t: string) => useApp.getState().say(t);

/** What a sheet has to fetch. Talking also gets the voice that answers, unless that's off. */
export function needs(s: VoiceStatus, why: 'talk' | 'hear', aloud: Aloud): { parts: VoicePart[]; mb: number } {
  const parts: VoicePart[] = [];
  if (why === 'talk' && !s.ears) parts.push('ears');
  if ((why === 'hear' || aloud !== 'never') && !s.mouth) parts.push('mouth');
  const mb = parts.reduce((n, p) => n + (p === 'ears' ? s.earsMb : s.mouthMb), parts.length ? s.toolsMb : 0);
  return { parts, mb };
}

/** The last request to be quiet: nothing new is said before it has landed. */
let hushed: Promise<unknown> = Promise.resolve();
const quiet = () => { hushed = api.speakStop().catch(() => {}); };

/** Reads one answer, also while it is still being written. */
class Reader {
  private split = new Sentences();
  private queue: string[] = [];
  private ended = false;
  private busy = false;
  private seen = '';
  over = false;

  constructor(private voice: number, private onEnd: (error?: string) => void) {}

  feed(text: string, done = false) {
    if (this.over || this.ended) return;
    const t = text.trimStart();
    // The answer was swapped for another one: what was said no longer counts.
    if (!t.startsWith(this.seen)) return this.stop();
    this.queue.push(...this.split.push(t, done));
    this.seen = t.slice(0, this.split.used);
    this.ended = done;
    this.run();
  }

  private async run() {
    if (this.busy) return;
    this.busy = true;
    try {
      await hushed;
      while (!this.over && this.queue.length) await api.speak(this.queue.shift()!, this.voice);
      if (this.over || !this.ended) return;
      await api.speakDone();
      if (!this.over) this.close();
    } catch (e) {
      if (!this.over) this.close(errorText(e));
    } finally {
      this.busy = false;
      // More may have arrived, or the end may have come, while waiting.
      if (!this.over && (this.queue.length || this.ended)) this.run();
    }
  }

  private close(error?: string) {
    this.over = true;
    if (error) quiet();
    this.onEnd(error);
  }

  stop() {
    if (this.over) return;
    quiet();
    this.close();
  }
}

let reader: Reader | null = null;
/** The answer being read while it is written, if any. */
let live: Reader | null = null;
/** Set when a message was spoken, so its answer is too. */
let talked = false;
/** Goes up when the microphone is used again or closed, so late news is ignored. */
let turn = 0;
let deliver: (text: string) => void = () => {};

function start(key: number | 'sample') {
  reader?.stop();
  const r = new Reader(useVoice.getState().voice, (error) => {
    if (reader === r) {
      reader = null;
      useVoice.setState({ speaking: null });
    }
    if (error) say(error);
  });
  reader = r;
  useVoice.setState({ speaking: key });
  return r;
}

export const useVoice = create<VoiceState>((set, get) => ({
  status: null,
  mic: 'off',
  wave: quietWave(),
  speaking: null,
  sheet: null,
  getting: null,
  problem: '',
  aloud: saved.aloud(),
  voice: saved.voice(),

  check: async () => {
    const status = await api.voiceStatus().catch(() => null);
    set({ status });
    return status;
  },

  get: async () => {
    const { sheet, status, aloud, getting } = get();
    if (!sheet || !status || getting !== null) return;
    const { parts, mb } = needs(status, sheet, aloud);
    set({ getting: 0, problem: '' });
    try {
      let before = 0;
      for (const [i, p] of parts.entries()) {
        const share = ((p === 'ears' ? status.earsMb : status.mouthMb) + (i ? 0 : status.toolsMb)) / mb;
        await api.voiceGet(p, (x) => set({ getting: before + x * share }));
        before += share;
      }
      say(sheet === 'talk' ? 'Ready. Tap the microphone and talk.' : 'Ready. Tap Listen on any answer.');
      set({ sheet: null });
    } catch (e) {
      set({ problem: errorText(e) });
      // The sheet may have been closed while it was fetching.
      if (!get().sheet) say(errorText(e));
    } finally {
      set({ getting: null });
      get().check();
    }
  },

  remove: async () => {
    get().hush();
    get().cancel();
    try {
      await api.voiceRemove();
      say('Voice removed.');
    } catch (e) {
      say(errorText(e));
    }
    await get().check();
  },

  listen: async (onText) => {
    if (get().mic !== 'off') return;
    get().hush();
    const mine = ++turn;
    set({ mic: 'opening', wave: quietWave(), problem: '' });
    const status = await get().check();
    if (turn !== mine) return;
    if (!status?.ears) return set({ mic: 'off', sheet: 'talk' });
    deliver = onText;
    try {
      await api.listenStart((e) => {
        if (turn !== mine) return;
        switch (e.kind) {
          case 'level': return set((s) => ({ wave: [...s.wave.slice(1), e.level] }));
          case 'finished': return void get().finish();
          case 'nothing': say('I didn’t hear anything.'); return get().cancel();
          case 'blocked': say(e.message); return get().cancel();
          case 'lost': say('The microphone was unplugged.'); return get().cancel();
        }
      });
      if (turn === mine) set({ mic: 'on' });
      else if (get().mic === 'off') api.listenCancel();
    } catch (e) {
      if (turn !== mine) return;
      set({ mic: 'off' });
      say(errorText(e));
    }
  },

  finish: async () => {
    if (get().mic !== 'on') return;
    const mine = ++turn;
    set({ mic: 'writing' });
    try {
      const text = await api.listenStop();
      if (turn !== mine) return;
      set({ mic: 'off' });
      if (text) deliver(text);
      else say('I didn’t catch that. Try again.');
    } catch (e) {
      if (turn !== mine) return;
      set({ mic: 'off' });
      say(errorText(e));
    }
  },

  cancel: () => {
    if (get().mic === 'off') return;
    turn++;
    set({ mic: 'off' });
    api.listenCancel();
  },

  read: async (key, text) => {
    if (get().speaking === key) return get().hush();
    const status = await get().check();
    if (!status?.mouth) return set({ sheet: 'hear', problem: '' });
    start(key).feed(text, true);
  },

  hush: () => reader?.stop(),

  setAloud: (aloud) => {
    localStorage.setItem('lh-aloud', aloud);
    set({ aloud });
  },

  setVoice: (voice) => {
    localStorage.setItem('lh-voice', String(voice));
    set({ voice });
    if (get().status?.mouth) {
      get().hush();
      get().read('sample', `Hi, I’m ${VOICES.find(([id]) => id === voice)![1]}. This is how I sound.`);
    }
  },
}));

/** Sends a spoken message, and has its answer read aloud. */
export function sendSpoken(text: string) {
  talked = true;
  useApp.getState().send(text);
  talked = false;
}

/** Follows the chat, so answers are read while they are being written. */
useApp.subscribe((s, p) => {
  const v = useVoice.getState();
  if (s.busy && !p.busy) {
    v.hush();
    live = null;
    const wanted = v.aloud === 'always' || (v.aloud === 'talk' && talked);
    // The answer will land right after the message that was just added.
    if (wanted && v.status?.mouth) live = start(s.turns.length);
    return;
  }
  if (typeof v.speaking === 'number' && s.turns !== p.turns && s.turns.length < p.turns.length) v.hush();
  if (s.convId !== p.convId && !s.busy) v.hush();
  if (!live) return;
  // Family mode may still swap an answer, so wait for the whole of it.
  if (s.busy === 'streaming' && s.stream !== p.stream && !s.settings?.family) live.feed(s.stream);
  if (!s.busy && p.busy) {
    const last = s.turns[s.turns.length - 1];
    if (last?.role === 'assistant' && !last.help) live.feed(last.text, true);
    else live.stop();
    live = null;
  }
});
