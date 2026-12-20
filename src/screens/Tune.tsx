import { useEffect, useState } from 'react';
import { api, errorText, type Params, type Tune as TuneT } from '../api';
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

const ECO: ['auto' | 'on' | 'off', string][] = [['auto', 'Auto'], ['on', 'Always'], ['off', 'Off']];
const ECO_SAY = { auto: 'On battery or when hot', on: 'Always on', off: 'Off' };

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

const AGES = [['under10', 'Under 10'], ['10to12', '10 to 12'], ['13to15', '13 to 15']];

export function Tune() {
  const { settings, models, activeId, saveTune, refresh, say, hardware } = useApp();
  const [adv, setAdv] = useState(false);
  const [upd, setUpd] = useState('');
  const [real, setReal] = useState(() => localStorage.getItem('showReal') === '1');
  const [pinFor, setPinFor] = useState<null | 'on' | 'off'>(null);
  const [pin, setPin] = useState('');
  const [age, setAge] = useState(settings?.familyAge ?? '10to12');
  const [pinError, setPinError] = useState('');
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

  const submitPin = async () => {
    try {
      if (pinFor === 'on') await api.familyOn(pin, age);
      else await api.familyOff(pin);
      say(pinFor === 'on' ? 'Family mode is on.' : 'Family mode is off.');
      setPinFor(null);
      setPin('');
      setPinError('');
      await refresh();
    } catch (e) {
      setPinError(errorText(e));
    }
  };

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


      <div className="field">
        <div className="row"><span style={{ fontWeight: 600 }}>Eco</span><span className="val">{ECO_SAY[settings.eco]}</span></div>
        <div className="chips" role="group" aria-label="Eco">
          {ECO.map(([id, label]) => (
            <button key={id} className={`chip ${settings.eco === id ? 'on' : ''}`} aria-pressed={settings.eco === id}
              onClick={async () => { await api.setEco(id); await refresh(); }}>{label}</button>
          ))}
        </div>
        <p className="hint" style={{ color: 'var(--soft)' }}>Half the processor and shorter answers. Cooler, quieter, longer battery.</p>
      </div>

      <div className="field">
        <div className="row"><span style={{ fontWeight: 600 }}>Safe mode</span><span className="val">{hardware?.safe ? 'On' : 'Off'}{settings.safe === 'auto' ? ' · auto' : ''}</span></div>
        <div className="chips" role="group" aria-label="Safe mode">
          {ECO.map(([id, label]) => (
            <button key={id} className={`chip ${settings.safe === id ? 'on' : ''}`} aria-pressed={settings.safe === id}
              onClick={async () => {
                await api.setSafe(id);
                useApp.setState({ hardware: await api.hardware() });
                await refresh();
              }}>{label === 'Always' ? 'On' : label}</button>
          ))}
        </div>
        <p className="hint" style={{ color: 'var(--soft)' }}>Keeps the AI off the graphics chip. A little slower, much steadier. Auto turns it on for 8 GB Macs.</p>
      </div>

      <button className={`switch-row ${fam ? 'on' : ''}`} role="switch" aria-checked={fam}
        onClick={() => { setPinFor(pinFor ? null : fam ? 'off' : 'on'); setPinError(''); setPin(''); }}>
        <span><b>Family mode</b><small>Kid-safe answers, locked with a PIN</small></span>
        <span className="track"><i /></span>
      </button>

      {pinFor && (
        <div className="pin rise">
          <label htmlFor="pin" style={{ fontSize: 14, fontWeight: 600 }}>
            {pinFor === 'off' ? 'Parent PIN to turn off' : settings.hasPin ? 'Parent PIN' : 'Choose a parent PIN (4 to 6 numbers)'}
          </label>
          <input id="pin" type="password" inputMode="numeric" autoFocus maxLength={6} value={pin}
            onChange={(e) => setPin(e.target.value.replace(/\D/g, ''))} onKeyDown={(e) => e.key === 'Enter' && submitPin()} />
          {pinFor === 'on' && (
            <div className="chips" role="group" aria-label="Age">
              {AGES.map(([id, label]) => (
                <button key={id} className={`chip ${age === id ? 'on' : ''}`} onClick={() => setAge(id)}>{label}</button>
              ))}
            </div>
          )}
          {pinError && <p className="error" role="alert">{pinError}</p>}
          <button className="btn" style={{ height: 44 }} disabled={pin.length < 4} onClick={submitPin}>
            {pinFor === 'on' ? 'Turn on' : 'Turn off'}
          </button>
          {pinFor === 'on' && <p className="hint muted" style={{ fontSize: 12 }}>No filter is perfect. Stay nearby for young children.</p>}
        </div>
      )}

      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', fontSize: 13 }}>
        <span className="mono" style={{ fontSize: 11.5, color: 'var(--faint)' }}>LocalHeart {settings.version}</span>
        <button className="link" style={{ fontSize: 13 }} onClick={() => {
          setUpd('Checking…');
          const got = (e: Event) => {
            const v = (e as CustomEvent<string>).detail;
            setUpd(v === 'error' ? 'Couldn’t check. Are you online?' : v ? `Version ${v} is ready. Use the pill at the top.` : 'You have the latest version.');
          };
          window.addEventListener('lh-checked', got, { once: true });
          window.dispatchEvent(new Event('lh-check'));
        }}>Check for updates</button>
      </div>
      {upd && <p className="hint" role="status" style={{ color: 'var(--soft)', marginTop: -12 }}>{upd}</p>}

      {!fam && (
        <div className="field" style={{ paddingTop: 8, borderTop: '1px solid var(--line)' }}>
          <button className="row link" style={{ height: 40, alignItems: 'center' }} aria-expanded={adv} onClick={() => setAdv(!adv)}>
            <span style={{ fontWeight: 400 }}>Advanced</span>
            <span style={{ transform: `rotate(${adv ? 180 : 0}deg)`, transition: 'transform .25s' }}><IconChevron /></span>
          </button>
          {adv && (
            <>
              <div className="adv rise">
                <div><span>temperature</span>{params.temperature}</div>
                <div><span>top_p</span>{params.topP}</div>
                <div><span>top_k</span>{params.topK}</div>
                <div><span>min_p</span>{params.minP}</div>
                <div><span>max_tokens</span>{params.maxTokens}</div>
                <div><span>ctx</span>{params.ctx}</div>
                <div><span>repeat_penalty</span>{params.repeatPenalty}</div>
              </div>
              <div style={{ display: 'flex', flexWrap: 'wrap', gap: 8 }}>
                <button className="ghost" onClick={async () => { await navigator.clipboard.writeText(await api.diagnostics()); say('Copied. Paste it into your bug report.'); }}>Copy diagnostics</button>
                <button className="ghost" onClick={async () => {
                  if (!confirm('Delete all chats, brains and settings? This cannot be undone.')) return;
                  await api.clearAll();
                  location.reload();
                }}>Clear all data</button>
              </div>
              <p className="mono" style={{ fontSize: 11, color: 'var(--faint)' }}>LocalHeart {settings.version} · MIT · by Ganesh</p>
            </>
          )}
        </div>
      )}
    </aside>
  );
}
