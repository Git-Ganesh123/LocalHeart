import { create } from 'zustand';
import { Sentences } from '../scripts/speech.mjs';
import { api, errorText, type VoicePart, type VoiceStatus } from './api';
import { useApp } from './store';

export type VoiceId = 'anna' | 'alba' | 'bella';
/** The voices to pick from, and the part each one needs. */
const VOICES: { id: VoiceId; name: string; part: 'pocket' | 'bella' }[] = [
  { id: 'anna', name: 'Anna', part: 'pocket' },
  { id: 'alba', name: 'Alba', part: 'pocket' },
  { id: 'bella', name: 'Bella', part: 'bella' },
];
/** The ones that run on this computer. */
export const voices = (s: VoiceStatus | null) => VOICES.filter((v) => !s || s[v.part]);
/** The picked voice, or the first that runs here. */
export const pick = (s: VoiceStatus | null, id: VoiceId) => voices(s).find((v) => v.id === id) ?? voices(s)[0];
const canSpeak = (s: VoiceStatus | null, id: VoiceId) => !!s?.[pick(s, id).part]?.ready;
/** When answers are read aloud on their own. */
export type Aloud = 'talk' | 'always' | 'never';

const saved = {
  aloud: () => (['always', 'never'].find((a) => a === localStorage.getItem('lh-aloud')) ?? 'talk') as Aloud,
  voice: () => VOICES.find((v) => v.id === localStorage.getItem('lh-voice'))?.id ?? 'anna',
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
  sheet: null | Why;
  /** The voice the sheet is getting, when it isn't the picked one yet. */
  next: VoiceId | null;
  /** Download progress, 0 to 1. */
  getting: number | null;
  problem: string;
  aloud: Aloud;
  voice: VoiceId;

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
  setVoice: (v: VoiceId) => void;
}

const quietWave = () => Array<number>(WAVE).fill(0);
const say = (t: string) => useApp.getState().say(t);

/** Why the sheet is open: to talk, to hear an answer, or to hear one that isn't in English. */
export type Why = 'talk' | 'hear' | 'languages';

/** What a sheet has to fetch. Talking also gets the voice that answers, unless that's off. */
export function needs(s: VoiceStatus, why: Why, aloud: Aloud, voice: VoiceId): { parts: [VoicePart, number][]; mb: number } {
  const want: VoicePart[] = why === 'languages' ? ['mouth'] : [];
  if (why === 'talk') want.push('ears');
  if (why === 'hear' || (why === 'talk' && aloud !== 'never')) {
    want.push(pick(s, voice).part);
    // Someone whose computer isn't in English will want its language too.
    if (!navigator.language.startsWith('en')) want.push('mouth');
  }
  let tools = s.toolsMb;
  const parts = want.filter((p) => !s[p]?.ready).map((p): [VoicePart, number] => {
    // The first part that uses the shared tools brings them along.
    const extra = p === 'pocket' ? 0 : tools;
    tools -= extra;
    return [p, s[p]!.mb + extra];
  });
  return { parts, mb: parts.reduce((n, [, mb]) => n + mb, 0) };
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

  /** `question` helps to tell which language the answer is in. */
  constructor(private voice: VoiceId, private question: string, private onEnd: (error?: string) => void) {}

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
      while (!this.over && this.queue.length) {
        const near = `${this.question}\n${this.seen}`.slice(-1000);
        await api.speak(this.queue.shift()!, near, this.voice);
      }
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

function start(key: number | 'sample', asked = true) {
  reader?.stop();
  const { status, voice } = useVoice.getState();
  const question = typeof key === 'number' ? useApp.getState().turns[key - 1]?.text ?? '' : '';
  const r = new Reader(pick(status, voice).id, question, (error) => {
    if (reader === r) {
      reader = null;
      useVoice.setState({ speaking: null });
    }
    if (error !== 'other-languages') return void (error && say(error));
    if (asked) useVoice.setState({ sheet: 'languages', next: null, problem: '' });
    else say('Tap Listen to add this language.');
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
  next: null,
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
    const { sheet, status, aloud, getting, next, voice } = get();
    if (!sheet || !status || getting !== null) return;
    const { parts, mb } = needs(status, sheet, aloud, next ?? voice);
    set({ getting: 0, problem: '' });
    try {
      let before = 0;
      for (const [p, size] of parts) {
        const share = size / mb;
        await api.voiceGet(p, (x) => set({ getting: before + x * share }));
        before += share;
      }
      await get().check();
      set({ sheet: null, next: null });
      if (next) get().setVoice(next);
      else say(sheet === 'talk' ? 'Ready. Tap the microphone and talk.' : 'Ready. Tap Listen on any answer.');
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
    if (!status?.ears.ready) return set({ mic: 'off', sheet: 'talk', next: null });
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
    if (!canSpeak(status, get().voice)) return set({ sheet: 'hear', next: null, problem: '' });
    start(key).feed(text, true);
  },

  hush: () => reader?.stop(),

  setAloud: (aloud) => {
    localStorage.setItem('lh-aloud', aloud);
    set({ aloud });
  },

  setVoice: (voice) => {
    const { status } = get();
    const { name, part } = pick(status, voice);
    // Already using voice: get this one too before switching to it.
    if (status?.used && !status[part]?.ready) return set({ sheet: 'hear', next: voice, problem: '' });
    localStorage.setItem('lh-voice', voice);
    set({ voice });
    if (canSpeak(status, voice)) {
      get().hush();
      get().read('sample', `Hi, I’m ${name}. This is how I sound.`);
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
    if (wanted && canSpeak(v.status, v.voice)) live = start(s.turns.length, false);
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
