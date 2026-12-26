import { Channel, invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

export type Fit = 'great' | 'ok' | 'big';

export interface FileOpt { quant: string; file: string; size: number; sha256?: string | null }

export interface Offer {
  id: string;
  name: string;
  real: string;
  tagline: string;
  summary: string;
  goodFor: string[];
  family: boolean;
  params: number;
  license: string;
  licenseUrl: string;
  restrictive: boolean;
  source: 'hf' | 'ollama' | 'file';
  repo: string;
  files: FileOpt[];
  color: string;
  gated: boolean;
  curated: boolean;
  /** Settings its makers recommend, when known. */
  best?: { temperature: number; topP: number; topK?: number; minP?: number; repeatPenalty?: number; by: string };
  /** "2025-04": when it came out, or was put online if found by search. */
  released?: string;
  /** "2024-08": the newest things it learned, when its makers say. */
  knows?: string;
  pick: FileOpt;
  fit: Fit;
  recommended: boolean;
  needGb: number;
  wordsPerSec: number;
}

export interface About {
  note: string;
  memories: string[];
  useFiles: boolean;
}

export interface Doc {
  id: number;
  name: string;
  chars: number;
  pieces: number;
}

export interface Hardware {
  ramGb: number;
  freeRamGb: number;
  cpuName: string;
  threads: number;
  gpuName: string | null;
  vramGb: number | null;
  backend: 'metal' | 'cuda' | 'vulkan' | 'cpu';
  budgetGb: number;
  speedGbs: number;
  tier: 'starter' | 'everyday' | 'power' | 'workstation';
  diskFreeGb: number;
  os: string;
  arch: string;
  safe: boolean;
}

export interface LocalModel {
  id: string;
  catalogId: string | null;
  name: string;
  real: string;
  source: string;
  repo: string;
  file: string;
  quant: string;
  size: number;
  license: string;
  color: string;
  family: boolean;
  params: number;
  status: 'downloading' | 'verifying' | 'ready' | 'paused' | 'failed';
  done: number;
  /** Put online, "2025-04", for a brain found by search. */
  released?: string | null;
}

export interface Tune { creativity: number; length: number; memory: number; preset: string }

/** Real engine numbers. maker: who recommends this brain's settings; tuned: theirs are in use now. */
export interface Params {
  temperature: number; topP: number; minP: number; topK: number; maxTokens: number; ctx: number; repeatPenalty: number;
  maker?: string; tuned: boolean;
}

export interface Settings {
  tune: Tune;
  params: Params;
  family: boolean;
  familyAge: string;
  hasPin: boolean;
  offline: boolean;
  onboarded: boolean;
  engineReady: boolean;
  version: string;
  eco: 'auto' | 'on' | 'off';
  safe: 'auto' | 'on' | 'off';
  crashed: boolean;
  /** Web search: on or off, and whose key they added. Without one it uses Wikipedia. */
  web: { on: boolean; own: WebService | null };
}

/** The search services people can bring a key from. */
export type WebService = 'Keenable' | 'Tavily' | 'Parallel';

/** Searches left on their key. `counted`: kept by LocalHeart, as the service doesn't say. `paid`: going past the free amount, `over`: by how many this month. */
export interface WebLeft { left: number; total: number; counted: boolean; paid: boolean; over: number }

/** What was looked up on the web for an answer. */
export interface Looked { query: string; by: string; sources: { title: string; url: string }[]; note: string | null }

export interface Vitals {
  level: 'rest' | 'calm' | 'busy' | 'strained';
  aiGb: number;
  cpu: number;
  freeGb: number;
  onBattery: boolean;
  battery: number | null;
  hot: boolean;
  eco: boolean;
}

/** `folder`: the one they picked for brains. `elsewhere`: how many brains are kept outside the current folder. */
export interface Storage { brains: number; engine: number; other: number; count: number; folder: string | null; elsewhere: number }

/** A model file, checked. `chats`: made for chatting, as far as it says. */
export type OwnFile = Offer & { chats: boolean };
/** One already on this computer, and the app or folder it's in. */
export type FoundFile = OwnFile & { path: string; from: string };

/** Listening ("ears") and speaking ("mouth"): what is ready, and the megabytes still to fetch. */
/** One part of voice: whether it's here, and the megabytes still to fetch. */
export interface VoicePartStatus { ready: boolean; mb: number }
/** ears listens, pocket is Anna and Alba (null where they can't run), bella is Bella, mouth is every other language. */
export interface VoiceStatus { ears: VoicePartStatus; mouth: VoicePartStatus; bella: VoicePartStatus; pocket: VoicePartStatus | null; toolsMb: number; used: number }
export type VoicePart = 'ears' | 'mouth' | 'pocket' | 'bella';
export type Heard =
  | { kind: 'level'; level: number }
  | { kind: 'finished' }
  | { kind: 'nothing' }
  | { kind: 'blocked'; message: string }
  | { kind: 'lost' };

export interface Conversation { id: string; title: string; modelId: string | null; updatedAt: number }
export interface Message { id: number; role: 'user' | 'assistant'; content: string; meta: string | null; web: Looked | null }

export interface Progress { id: string; status: LocalModel['status']; done: number; total: number; speed: number; message?: string | null }

export type ChatEvent =
  | { kind: 'started'; conversationId: string }
  | { kind: 'phase'; phase: 'searching' | 'engine' | 'waking' | 'thinking'; progress: number | null }
  | { kind: 'web'; web: Looked }
  | { kind: 'token'; text: string }
  | { kind: 'replace'; text: string }
  | { kind: 'help' }
  | { kind: 'done'; meta: string };

export type QuickTask = 'ask' | 'sum' | 'rewrite' | 'fix';
export interface Said { role: 'user' | 'assistant'; text: string }
export interface QuickInfo {
  on: boolean; keys: string; options: string[]; problem: string | null; brain: { name: string; color: string } | null;
}

export const api = {
  hardware: () => invoke<Hardware>('get_hardware'),
  catalog: () => invoke<Offer[]>('get_catalog'),
  search: (query: string) => invoke<Offer[]>('search_models', { query }),
  checkFile: (path: string) => invoke<OwnFile>('check_file', { path }),
  findFiles: (folder: string | null = null) => invoke<FoundFile[]>('find_files', { folder }),
  setBrainsFolder: (folder: string | null) => invoke<void>('set_brains_folder', { folder }),
  moveBrains: (onProgress: (p: number) => void) => {
    const ch = new Channel<number>();
    ch.onmessage = onProgress;
    return invoke<void>('move_brains', { onProgress: ch });
  },
  addFile: (path: string, name: string | null, onProgress: (p: number) => void) => {
    const ch = new Channel<number>();
    ch.onmessage = onProgress;
    return invoke<LocalModel>('add_file', { path, name, onProgress: ch });
  },
  models: () => invoke<LocalModel[]>('list_models'),
  download: (model: Offer, accepted: boolean) =>
    invoke<LocalModel>('start_download', { req: { model, pick: model.pick, accepted } }),
  pause: (id: string) => invoke<void>('pause_download', { id }),
  resume: (id: string) => invoke<void>('resume_download', { id }),
  remove: (id: string) => invoke<void>('remove_model', { id }),
  send: (req: { conversationId: string | null; modelId: string; text: string; retry?: boolean; ephemeral?: boolean; today?: string }, onEvent: (e: ChatEvent) => void) => {
    const ch = new Channel<ChatEvent>();
    ch.onmessage = onEvent;
    return invoke<string>('send_message', { req, onEvent: ch });
  },
  warmUp: (id: string) => invoke<void>('warm_up', { id }),
  stop: () => invoke<void>('stop_reply'),
  vitals: () => invoke<Vitals>('get_vitals'),
  setSafe: (mode: 'auto' | 'on' | 'off') => invoke<void>('set_safe', { mode }),
  setEco: (mode: 'auto' | 'on' | 'off') => invoke<void>('set_eco', { mode }),
  shareBrain: (model: Offer, pick: FileOpt, withTune: boolean) => invoke<{ code: string; link: string }>('share_brain', { model, pick, withTune }),
  saveShare: (path: string, code: string) => invoke<void>('save_share', { path, code }),
  openShare: (text: string) => invoke<{ offer: Offer; tune: Tune | null }>('open_share', { text }),
  openShareFile: (path: string) => invoke<{ offer: Offer; tune: Tune | null }>('open_share_file', { path }),
  checkUpdate: () => invoke<string | null>('check_update'),
  getAbout: () => invoke<About>('get_about'),
  setAbout: (about: About) => invoke<About>('set_about', { about }),
  listDocs: () => invoke<Doc[]>('list_docs'),
  addDocs: (paths: string[]) => invoke<{ added: Doc[]; problems: string[] }>('add_docs', { paths }),
  removeDoc: (id: number) => invoke<void>('remove_doc', { id }),
  conversations: () => invoke<Conversation[]>('list_conversations'),
  messages: (id: string) => invoke<Message[]>('get_messages', { id }),
  deleteConversation: (id: string) => invoke<void>('delete_conversation', { id }),
  settings: () => invoke<Settings>('get_settings'),
  setTune: (tune: Tune) => invoke<void>('set_tune', { tune }),
  brainParams: (modelId: string | null, tune: Tune) => invoke<Params>('brain_params', { modelId, tune }),
  setOffline: (on: boolean) => invoke<void>('set_offline', { on }),
  setWeb: (on: boolean) => invoke<void>('set_web', { on }),
  setWebKey: (key: string, service: WebService | null = null) => invoke<void>('set_web_key', { key, service }),
  setWebPaid: (paid: boolean) => invoke<void>('set_web_paid', { paid }),
  webLeft: () => invoke<WebLeft | null>('web_left'),
  setOnboarded: () => invoke<void>('set_onboarded'),
  familyOn: (pin: string, age: string) => invoke<void>('family_on', { pin, age }),
  familyOff: (pin: string) => invoke<void>('family_off', { pin }),
  clearAll: (pin?: string) => invoke<void>('clear_all_data', { pin }),
  diagnostics: () => invoke<string>('diagnostics'),
  chatFileName: (id: string) => invoke<string>('chat_file_name', { id }),
  exportChat: (id: string, path: string) => invoke<string>('export_chat', { id, path }),
  storage: () => invoke<Storage>('get_storage'),
  showDataFolder: () => invoke<void>('show_data_folder'),
  clearChats: (pin?: string) => invoke<void>('clear_chats', { pin }),
  quickInfo: () => invoke<QuickInfo>('quick_info'),
  setQuick: (on: boolean, keys: string) => invoke<void>('set_quick', { on, keys }),
  quickOpen: () => invoke<void>('quick_open'),
  quickClose: () => invoke<void>('quick_close'),
  quickStop: () => invoke<void>('quick_stop'),
  quickCopied: () => invoke<string>('quick_copied'),
  quickAsk: (task: QuickTask, text: string, history: Said[], onEvent: (e: ChatEvent) => void) => {
    const ch = new Channel<ChatEvent>();
    ch.onmessage = onEvent;
    return invoke<void>('quick_ask', { task, text, history, onEvent: ch });
  },
  quickContinue: (turns: Said[]) => invoke<void>('quick_continue', { turns }),
  onQuickOpen: (fn: () => void) => listen('quick-open', fn),
  onQuickContinue: (fn: (conv: string | null) => void) => listen<string | null>('quick-continue', (e) => fn(e.payload)),
  voiceStatus: () => invoke<VoiceStatus>('voice_status'),
  voiceGet: (part: VoicePart, onProgress: (p: number) => void) => {
    const ch = new Channel<number>();
    ch.onmessage = onProgress;
    return invoke<void>('voice_get', { part, onProgress: ch });
  },
  voiceRemove: () => invoke<void>('voice_remove'),
  listenStart: (onEvent: (e: Heard) => void) => {
    const ch = new Channel<Heard>();
    ch.onmessage = onEvent;
    return invoke<void>('listen_start', { onEvent: ch });
  },
  listenStop: () => invoke<string>('listen_stop'),
  listenCancel: () => invoke<void>('listen_cancel'),
  speak: (text: string, near: string, voice: string) => invoke<void>('speak', { text, near, voice }),
  speakDone: () => invoke<void>('speak_done'),
  speakStop: () => invoke<void>('speak_stop'),
  onVoiceStop: (fn: () => void) => listen('voice-stop', fn),
  /** Files dropped on the window. */
  onDrop: (fn: (paths: string[]) => void) => listen<{ paths: string[] }>('tauri://drag-drop', (e) => fn(e.payload.paths)),
  onMenu: (fn: (action: string) => void) => listen<string>('menu', (e) => fn(e.payload)),
  onProgress: (fn: (p: Progress) => void) => listen<Progress>('download', (e) => fn(e.payload)),
  onGuard: (fn: (msg: string) => void) => listen<string>('guard', (e) => fn(e.payload)),
};

export const gb = (bytes: number) => (bytes / 1e9).toFixed(bytes >= 1e10 ? 0 : 1);

export function errorText(e: unknown) {
  return typeof e === 'string' ? e : e instanceof Error ? e.message : 'Something went wrong.';
}
