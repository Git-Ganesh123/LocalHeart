import { useEffect, useState } from 'react';
import { api, type Params, type Tune as TuneT } from '../api';
import { IconClose, IconChevron } from '../components/Icons';
import { useApp } from '../store';

const PRESETS: [string, string, Omit<TuneT, 'preset'>][] = [
  ['friend', 'Friend', { creativity: 2, length: 1, memory: 3 }],
  ['homework', 'Homework', { creativity: 1, length: 2, memory: 2 }],
  ['stories', 'Stories', { creativity: 4, length: 3, memory: 3 }],
  ['ideas', 'Ideas', { creativity: 3, length: 2, memory: 2 }],
  ['precise', 'Precise', { creativity: 0, length: 1, memory: 2 }],
  ['code', 'Code', { creativity: 0, length: 3, memory: 4 }],
];
const FAMILY = ['friend', 'homework', 'stories', 'ideas'];

const SLIDERS: { key: 'creativity' | 'length' | 'memory'; label: string; ends: [string, string]; words: string[]; say: string[] }[] = [
  {
    key: 'creativity', label: 'Imagination', ends: ['Sticks to facts', 'Wild ideas'],
    words: ['Careful', 'Mostly facts', 'Balanced', 'Imaginative', 'Wild'],
    say: ['Answers stick closely to facts.', 'Answers stay mostly factual.', 'A mix of facts and fresh ideas.', 'Answers get playful and inventive.', 'Expect surprises.'],
  },
  {
    key: 'length', label: 'Answer length', ends: ['Short', 'Detailed'],
    words: ['Tiny', 'Short', 'Medium', 'Long', 'Very long'],
    say: ['A sentence or three.', 'Short and to the point.', 'As long as it needs.', 'Detailed answers.', 'Thorough, with examples.'],
  },
  {
    key: 'memory', label: 'Memory', ends: ['Faster', 'Remembers more'],
    words: ['A little', 'Some', 'Normal', 'Lots', 'Loads'],
    say: ['Remembers the last few messages. Fastest.', 'Remembers a short chat.', 'Remembers a normal chat.', 'Remembers long chats. Uses more memory.', 'Remembers very long chats. Needs lots of memory.'],
  },
];


type P = 'temperature' | 'topP' | 'topK' | 'minP' | 'maxTokens' | 'ctx';
const REAL: Record<'creativity' | 'length' | 'memory', [P, string, string][]> = {
  creativity: [
    ['temperature', 'temperature', 'how adventurous each word pick is'],
    ['topP', 'top_p', 'shortlist keeps this share of likely words'],
    ['topK', 'top_k', 'and at most this many words'],
    ['minP', 'min_p', 'drops words far less likely than the favourite'],
  ],
  length: [['maxTokens', 'max_tokens', 'longest answer, in tokens (about ¾ word each)']],
  memory: [['ctx', 'ctx', 'tokens of chat it can see at once']],
};

function Real({ rows, params }: { rows: [P, string, string][]; params: Record<P, number> }) {
  return (
    <div className="real rise">
      {rows.map(([k, name, say]) => (
        <div key={k} className="real-row">
          <span className="mono">{name}</span>
          <b key={params[k]} className="mono real-val">{params[k]}</b>
          <small>{say}</small>
        </div>
      ))}
    </div>
  );
}


export function Tune() {
  const { settings, models, activeId, saveTune, openSettings } = useApp();
  const [adv, setAdv] = useState(false);
  const [real, setReal] = useState(() => localStorage.getItem('showReal') === '1');
  const [brain, setBrain] = useState<Params | null>(null);
  const tune = settings?.tune;
  // The real numbers for the brain in use: its makers' settings, when known.
  useEffect(() => {
    let live = true;
    if (!tune) return;
    api.brainParams(activeId, tune).then((p) => live && setBrain(p)).catch(() => live && setBrain(null));
    return () => { live = false; };
  }, [activeId, tune]);
  if (!settings) return null;
  const t = settings.tune;
  const params = brain ?? settings.params;
  const realName = models.find((m) => m.id === activeId)?.real;
  const fam = settings.family;
  const name = models.find((m) => m.id === activeId)?.name ?? 'your AI';

  return (
    <aside className="drawer scroll" aria-label="Tune">
      <div className="drawer-head">
        <h2>Tune {name}</h2>
        <button className="close" aria-label="Close" onClick={() => useApp.setState({ panel: null })}><IconClose /></button>
      </div>

      <div className="field">
        <span style={{ fontWeight: 600 }}>Personality</span>
        <div className="presets" role="group" aria-label="Personality">
          {PRESETS.filter(([id]) => !fam || FAMILY.includes(id)).map(([id, label, vals]) => (
            <button key={id} className={`preset ${t.preset === id ? 'on' : ''}`} aria-pressed={t.preset === id}
              onClick={() => saveTune(fam ? { ...t, preset: id } : { ...vals, preset: id })}>{label}</button>
          ))}
        </div>
      </div>

      {!fam && (
        <button className={`real-toggle ${real ? 'on' : ''}`} role="switch" aria-checked={real}
          onClick={() => { localStorage.setItem('showReal', real ? '0' : '1'); setReal(!real); }}>
          <span className="track"><i /></span>Show what's changing
        </button>
      )}

      {!fam &&
        SLIDERS.map((s) => (
          <div className="field" key={s.key}>
            <div className="row"><label htmlFor={`s-${s.key}`}>{s.label}</label><span className="val">{s.key === 'creativity' && params.tuned ? 'Maker’s pick' : s.words[t[s.key]]}</span></div>
            <input id={`s-${s.key}`} type="range" min={0} max={4} step={1} value={t[s.key]}
              onChange={(e) => saveTune({ ...t, [s.key]: Number(e.target.value) })} />
            <div className="row hint"><span style={{ fontWeight: 400 }}>{s.ends[0]}</span><span>{s.ends[1]}</span></div>
            <p className="hint" style={{ color: 'var(--soft)' }}>
              {s.key === 'creativity' && params.tuned ? `Set the way ${params.maker} recommends for ${realName ?? name}.` : s.say[t[s.key]]}
            </p>
            {s.key === 'creativity' && params.maker && !params.tuned && (
              <button className="link maker-reset" onClick={() => saveTune({ ...t, creativity: 2 })}>Use {params.maker}’s pick</button>
            )}
            {real && <Real rows={REAL[s.key]} params={params as unknown as Record<P, number>} />}
          </div>
        ))}

      {!fam && (
        <div className="field" style={{ paddingTop: 8, borderTop: '1px solid var(--line)' }}>
          <button className="row link" style={{ height: 40, alignItems: 'center' }} aria-expanded={adv} onClick={() => setAdv(!adv)}>
            <span style={{ fontWeight: 400 }}>Advanced</span>
            <span style={{ transform: `rotate(${adv ? 180 : 0}deg)`, transition: 'transform .25s' }}><IconChevron /></span>
          </button>
          {adv && (
            <div className="adv rise">
              <div><span>temperature</span>{params.temperature}</div>
              <div><span>top_p</span>{params.topP}</div>
              <div><span>top_k</span>{params.topK}</div>
              <div><span>min_p</span>{params.minP}</div>
              <div><span>max_tokens</span>{params.maxTokens}</div>
              <div><span>ctx</span>{params.ctx}</div>
              <div><span>repeat_penalty</span>{params.repeatPenalty}</div>
            </div>
          )}
        </div>
      )}

      <button className="link tune-more" onClick={() => openSettings()}>
        {fam ? 'Family mode is on · Settings' : 'Eco, safe mode and family mode are in Settings'}
      </button>
    </aside>
  );
}
