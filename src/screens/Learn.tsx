import { useEffect, useMemo, useState, type ReactNode } from 'react';
import { Heart } from '../components/Heart';
import { IconArrow, IconBack, IconClose, IconGlobe } from '../components/Icons';
import { useApp } from '../store';

/* ---------- a tiny next-word model to play with ---------- */

const WORDS = ['blue', 'clear', 'grey', 'dark', 'bright', 'falling', 'purple', 'soup'];
const BASE = [0.46, 0.2, 0.12, 0.08, 0.06, 0.04, 0.025, 0.015];

function withHeat(t: number) {
  const w = BASE.map((p) => Math.pow(p, 1 / Math.max(t, 0.05)));
  const s = w.reduce((a, b) => a + b, 0);
  return w.map((x) => x / s);
}

/** Picks a word every so often from the allowed ones, to show the dice roll. */
function useRoll(probs: number[], kept: boolean[], every = 1400) {
  const [pick, setPick] = useState(0);
  useEffect(() => {
    const roll = () => {
      const total = probs.reduce((a, p, i) => a + (kept[i] ? p : 0), 0);
      let r = Math.random() * total;
      for (let i = 0; i < probs.length; i++) {
        if (!kept[i]) continue;
        r -= probs[i];
        if (r <= 0) return setPick(i);
      }
    };
    roll();
    const id = setInterval(roll, every);
    return () => clearInterval(id);
  }, [probs.join(), kept.join(), every]);
  return pick;
}

function Bars({ probs, kept = probs.map(() => true), pick, line }: { probs: number[]; kept?: boolean[]; pick?: number; line?: number }) {
  return (
    <div className="bars">
      <p className="prompt">The sky is <span className="blank">{pick !== undefined && kept[pick] ? WORDS[pick] : '___'}</span></p>
      {probs.map((p, i) => (
        <div key={WORDS[i]} className={`pb ${kept[i] ? '' : 'out'} ${pick === i ? 'picked' : ''}`} style={{ animationDelay: `${i * 0.06}s` }}>
          <span className="w">{WORDS[i]}</span>
          <span className="bt"><i style={{ width: `${Math.max(p * 100, 0.6)}%` }} /></span>
          <span className="n">{Math.round(p * 100)}%</span>
        </div>
      ))}
      {line !== undefined && <span className="cutline" style={{ top: `${line}px` }} />}
    </div>
  );
}

function Dial({ label, min, max, step, value, set, show }: { label: string; min: number; max: number; step: number; value: number; set: (v: number) => void; show: string }) {
  return (
    <label className="dial">
      <span>{label}</span>
      <input type="range" min={min} max={max} step={step} value={value} onChange={(e) => set(Number(e.target.value))} />
      <b className="mono">{show}</b>
    </label>
  );
}

/* ---------- the slides ---------- */

function Tokens() {
  const parts = ['Local', 'Heart', ' under', 'stands', ' un', 'believ', 'able', ' ideas'];
  return (
    <div className="viz tokens">
      {parts.map((p, i) => (
        <span key={i} className="tok" style={{ animationDelay: `${0.3 + i * 0.18}s` }}>{p}</span>
      ))}
    </div>
  );
}

function NextWord() {
  const kept = BASE.map(() => true);
  const pick = useRoll(BASE, kept);
  return <div className="viz"><Bars probs={BASE} pick={pick} /></div>;
}

function Temperature() {
  const [t, setT] = useState(0.7);
  const probs = useMemo(() => withHeat(t), [t]);
  const kept = probs.map(() => true);
  const pick = useRoll(probs, kept);
  return (
    <div className="viz">
      <Bars probs={probs} pick={pick} />
      <Dial label="temperature" min={0.1} max={1.6} step={0.05} value={t} set={setT}
        show={`${t.toFixed(2)} · ${t < 0.4 ? 'careful' : t < 1 ? 'balanced' : 'wild'}`} />
    </div>
  );
}

function TopK() {
  const [k, setK] = useState(3);
  const kept = BASE.map((_, i) => i < k);
  const pick = useRoll(BASE, kept);
  return (
    <div className="viz">
      <Bars probs={BASE} kept={kept} pick={pick} />
      <Dial label="top-k" min={1} max={8} step={1} value={k} set={setK} show={`${k} word${k > 1 ? 's' : ''}`} />
    </div>
  );
}

function TopP() {
  const [p, setP] = useState(0.8);
  let sum = 0;
  const kept = BASE.map((x) => { const keep = sum < p; sum += x; return keep; });
  const pick = useRoll(BASE, kept);
  return (
    <div className="viz">
      <Bars probs={BASE} kept={kept} pick={pick} />
      <Dial label="top-p" min={0.1} max={1} step={0.05} value={p} set={setP} show={`${Math.round(p * 100)}% of the chance`} />
    </div>
  );
}

function MinP() {
  const [m, setM] = useState(0.1);
  const kept = BASE.map((x) => x >= m * BASE[0]);
  const pick = useRoll(BASE, kept);
  return (
    <div className="viz">
      <Bars probs={BASE} kept={kept} pick={pick} />
      <Dial label="min-p" min={0} max={0.6} step={0.02} value={m} set={setM} show={`at least ${Math.round(m * 100)}% of “blue”`} />
    </div>
  );
}

function Context() {
  const lines = ['Hi! I’m planning a trip.', 'Nice! Where to?', 'Japan, in spring.', 'Cherry blossom season!', 'What should I pack?', 'Layers and comfy shoes.', 'And for Kyoto?', 'Temples need modest clothes.'];
  return (
    <div className="viz context">
      <div className="window"><span className="mono">what it can see</span></div>
      <div className="flow">
        {[...lines, ...lines].map((l, i) => (
          <div key={i} className={`bub ${i % 2 ? 'bot' : 'you'}`}>{l}</div>
        ))}
      </div>
    </div>
  );
}

function Size() {
  const opts = [['Q8', 8.5, 1], ['Q6', 6.6, 0.8], ['Q4', 4.9, 0.6]] as const;
  const [q, setQ] = useState(2);
  const [label, gbs, scale] = opts[q];
  return (
    <div className="viz size">
      <div className="numgrid" style={{ transform: `scale(${scale})` }}>
        {Array.from({ length: 96 }, (_, i) => <i key={i} style={{ animationDelay: `${(i % 12) * 0.05 + Math.floor(i / 12) * 0.04}s` }} />)}
      </div>
      <div className="seg" role="group" aria-label="Quantisation">
        {opts.map(([l], i) => <button key={l} className={q === i ? 'on' : ''} onClick={() => setQ(i)}>{l}</button>)}
      </div>
      <p className="mono muted">8 billion numbers · {label} · {gbs} GB</p>
    </div>
  );
}

function MemorySpeed() {
  const hw = useApp((s) => s.hardware);
  const ram = hw ? Math.round(hw.ramGb) : 16;
  const ai = hw ? hw.budgetGb : 10;
  const keep = Math.max(ram - ai, 0);
  return (
    <div className="viz mem">
      <p className="mono muted">{hw ? 'Your computer' : 'A 16 GB computer'} · {ram} GB memory</p>
      <div className="ram">
        <span className="keep" style={{ flexGrow: keep }}><b>kept for you</b>{keep.toFixed(1)} GB</span>
        <span className="ai" style={{ flexGrow: ai }}><b>AI can use</b>{ai.toFixed(1)} GB</span>
      </div>
      <div className="speed">
        {Array.from({ length: 14 }, (_, i) => <span key={i} style={{ animationDelay: `${i * 0.12}s` }}>word</span>)}
      </div>
    </div>
  );
}

function Wrong() {
  const probs = [0.41, 0.33, 0.14, 0.12];
  const words = ['1889', '1887', '1901', 'never'];
  return (
    <div className="viz">
      <div className="bars">
        <p className="prompt">The Eiffel Tower opened in <span className="blank">1887</span></p>
        {probs.map((p, i) => (
          <div key={i} className={`pb ${i === 1 ? 'picked wrong' : ''}`} style={{ animationDelay: `${i * 0.06}s` }}>
            <span className="w">{words[i]}</span>
            <span className="bt"><i style={{ width: `${p * 100}%` }} /></span>
            <span className="n">{Math.round(p * 100)}%</span>
          </div>
        ))}
      </div>
    </div>
  );
}

function Versus() {
  const [turn, setTurn] = useState(0);
  useEffect(() => {
    const t = setInterval(() => setTurn((x) => (x + 1) % 3), 1500);
    return () => clearInterval(t);
  }, []);
  // 0: left answers, 1: right answers, 2: you pick the winner
  return (
    <div className="viz center">
      <div className="lvs">
        <div className={`lvs-side ${turn === 0 ? 'on' : ''} ${turn === 2 ? 'win' : ''}`}>
          <Heart size={96} color="#FF7A3D" mode={turn === 0 ? 'think' : 'still'} />
          <span className="mono">{turn === 0 ? 'answering…' : turn === 2 ? 'winner' : 'resting'}</span>
        </div>
        <span className="lvs-vs mono">vs</span>
        <div className={`lvs-side ${turn === 1 ? 'on' : ''}`}>
          <Heart size={96} color="#8AB4FF" mode={turn === 1 ? 'think' : 'still'} />
          <span className="mono">{turn === 1 ? 'answering…' : 'resting'}</span>
        </div>
      </div>
    </div>
  );
}

const PAGES = ['news site', 'encyclopedia', 'official page'];

function Web() {
  const [on, setOn] = useState(true);
  return (
    <div className="viz lweb">
      <p className="lweb-ask">Who won last night?</p>
      <div className={`lweb-pages ${on ? '' : 'out'}`} key={String(on)}>
        <IconGlobe />
        {PAGES.map((p, i) => <span key={p} style={{ animationDelay: `${0.3 + i * 0.25}s` }}>{p}</span>)}
      </div>
      <p className={`lweb-say ${on ? 'good' : ''}`}>{on ? 'The home team, 3 to 1. [1]' : 'I only know things up to last year.'}</p>
      <div className="seg" role="group" aria-label="Search the web">
        <button className={on ? '' : 'on'} aria-pressed={!on} onClick={() => setOn(false)}>From memory</button>
        <button className={on ? 'on' : ''} aria-pressed={on} onClick={() => setOn(true)}>With the web</button>
      </div>
    </div>
  );
}

type Slide = { title: string; line: string; keys?: [string, string][]; viz: ReactNode; time?: number; act?: [string, () => void]; noFamily?: boolean };

const ALL: Slide[] = [
  { title: 'How your AI thinks', line: 'A few short slides. Play with the sliders as you go.', viz: <div className="viz center"><Heart size={170} ripple /></div> },
  { title: 'It reads in tokens', line: 'Text is cut into small pieces. About 3 tokens make 2 words.', keys: [['token', 'a piece of a word']], viz: <Tokens /> },
  { title: 'Then it guesses the next one', line: 'It scores every possible next token, picks one, and repeats. Very fast.', keys: [['prediction', 'one token at a time']], viz: <NextWord /> },
  { title: 'Temperature', line: 'Low sticks to the safest words. High lets unlikely words in. Watch the bars.', keys: [['temperature', 'Imagination in Tune']], viz: <Temperature />, time: 13 },
  { title: 'Top-k', line: 'Only the k likeliest tokens may be picked. Everything else is out.', keys: [['top-k', 'a fixed shortlist']], viz: <TopK />, time: 12 },
  { title: 'Top-p', line: 'Keep the likeliest tokens until they add up to p. The shortlist grows or shrinks to fit.', keys: [['top-p', 'set by Imagination']], viz: <TopP />, time: 12 },
  { title: 'Min-p', line: 'Drop any token far less likely than the favourite. LocalHeart uses this with top-p.', keys: [['min-p', 'set by Imagination']], viz: <MinP />, time: 12 },
  { title: 'Context window', line: 'It only sees the latest part of the chat. Older messages slide out of view.', keys: [['context', 'Memory in Tune']], viz: <Context /> },
  { title: 'Parameters and size', line: 'A model is billions of numbers. Rounding them (quantising) makes the file smaller, a little less sharp.', keys: [['parameters', '8B = 8 billion'], ['Q4, Q6', 'how much it’s rounded']], viz: <Size />, time: 11 },
  { title: 'Memory and speed', line: 'The whole model sits in memory while you chat. LocalHeart keeps room for your other apps.', keys: [['RAM', 'your computer’s memory'], ['words/s', 'reply speed']], viz: <MemorySpeed /> },
  { title: 'It can be wrong', line: 'It predicts likely words. By itself, it doesn’t look things up. Check anything important.', keys: [['hallucination', 'a confident mistake']], viz: <Wrong /> },
  { title: 'Search the web', line: 'Turn it on, and any brain can read fresh pages before it answers. Only your question goes out.', keys: [['the globe', 'in the sidebar'], ['one key', 'works with every brain']], viz: <Web />, time: 11, act: ['Set it up', () => useApp.setState({ sheet: 'web' })], noFamily: true },
  { title: 'Brain vs brain', line: 'Ask two brains the same question, then pick the better answer. They take turns, so only one sits in memory.', keys: [['Compare', 'top of any chat'], ['one at a time', 'keeps your computer smooth']], viz: <Versus /> },
  { title: 'You’re ready', line: 'Every setting you just saw lives in Tune, in plain words.', viz: <div className="viz center"><Heart size={150} mode="think" /></div> },
];

export function Learn() {
  const { go, models, sheet } = useApp();
  const family = useApp((s) => s.settings?.family);
  const SLIDES = useMemo(() => ALL.filter((x) => !family || !x.noFamily), [family]);
  const [i, setI] = useState(0);
  const [playing, setPlaying] = useState(true);
  const s = SLIDES[i];
  const last = i === SLIDES.length - 1;
  const ms = (s.time ?? 8) * 1000;

  useEffect(() => {
    if (!playing || last || sheet) return;
    const id = setTimeout(() => setI((n) => n + 1), ms);
    return () => clearTimeout(id);
  }, [i, playing, last, ms, sheet]);

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (useApp.getState().sheet) return;
      if (e.key === 'ArrowRight') { setPlaying(false); setI((n) => Math.min(n + 1, SLIDES.length - 1)); }
      if (e.key === 'ArrowLeft') { setPlaying(false); setI((n) => Math.max(n - 1, 0)); }
      if (e.key === 'Escape') go('chat');
    };
    window.addEventListener('keydown', key);
    return () => window.removeEventListener('keydown', key);
  }, [go, SLIDES.length]);

  const hasModel = models.some((m) => m.status === 'ready');

  return (
    <section className="screen learn" onPointerDown={(e) => { if ((e.target as HTMLElement).closest('.viz')) setPlaying(false); }}>
      <header className="learn-top">
        <div className="dots-nav" role="tablist" aria-label="Slides">
          {SLIDES.map((x, n) => (
            <button key={n} role="tab" aria-selected={n === i} aria-label={x.title} className={n === i ? 'on' : n < i ? 'seen' : ''}
              onClick={() => { setPlaying(false); setI(n); }}>
              {n === i && playing && !last && <i key={i} style={{ animationDuration: `${ms}ms` }} />}
            </button>
          ))}
        </div>
        <button className="link" onClick={() => setPlaying(!playing)}>{playing ? 'Pause' : 'Play'}</button>
        <button className="icon-btn" aria-label="Close" onClick={() => go('chat')}><IconClose /></button>
      </header>

      <div className="slide" key={i}>
        <div className="stage">{s.viz}</div>
        <div className="copy">
          <span className="mono step">{String(i + 1).padStart(2, '0')} / {SLIDES.length}</span>
          <h2>{s.title}</h2>
          <p>{s.line}</p>
          {s.keys && (
            <div className="keys">
              {s.keys.map(([k, v]) => <span key={k} className="key"><b className="mono">{k}</b>{v}</span>)}
            </div>
          )}
          {s.act && <div className="acts"><button className="ghost" onClick={() => { setPlaying(false); s.act![1](); }}>{s.act[0]}</button></div>}
          {last && (
            <div className="acts">
              <button className="btn" onClick={() => go(hasModel ? 'chat' : 'pick')}>{hasModel ? 'Start chatting' : 'Pick a brain'} <IconArrow /></button>
              <button className="ghost" onClick={() => { go('chat'); useApp.setState({ panel: 'tune' }); }}>Open Tune</button>
            </div>
          )}
        </div>
      </div>

      <footer className="learn-nav">
        <button className="ghost" disabled={i === 0} onClick={() => { setPlaying(false); setI(i - 1); }}><IconBack />Back</button>
        {!last && <button className="ghost" onClick={() => { setPlaying(false); setI(i + 1); }}>Next<IconArrow /></button>}
      </footer>
    </section>
  );
}
