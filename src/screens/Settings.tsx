import { open } from '@tauri-apps/plugin-dialog';
import { openUrl } from '@tauri-apps/plugin-opener';
import { useEffect, useState, type ReactNode } from 'react';
import changelog from '../../CHANGELOG.md?raw';
import { parseNotes } from '../../scripts/notes.mjs';
import { api, errorText, gb, type QuickInfo, type Storage } from '../api';
import { REPO, SITE, checkUpdates, keyLabel } from '../actions';
import { useApp } from '../store';
import { pick, useVoice, voices, type Aloud } from '../voice';
import { WebKey, toggleWeb, useWeb } from '../components/Web';
import { Sure } from '../components/Sure';
import { VoiceSheet } from '../components/Voice';
import { THEMES, savedTheme, setTheme, type Theme } from '../theme';

export const RELEASES = parseNotes(changelog);

const MODES: ['auto' | 'on' | 'off', string][] = [['auto', 'Auto'], ['on', 'On'], ['off', 'Off']];
const AGES = [['under10', 'Under 10'], ['10to12', '10 to 12'], ['13to15', '13 to 15']];

function Row({ title, hint, children }: { title: string; hint?: string; children?: ReactNode }) {
  return (
    <div className="set-row">
      <div className="set-text"><b>{title}</b>{hint && <small>{hint}</small>}</div>
      {children && <div className="set-ctl">{children}</div>}
    </div>
  );
}

function Switch({ on, label, onClick }: { on: boolean; label: string; onClick: () => void }) {
  return (
    <button className={`set-switch ${on ? 'on' : ''}`} role="switch" aria-checked={on} aria-label={label} onClick={onClick}>
      <span className="track"><i /></span>
    </button>
  );
}

/** Where brains are kept, and moving them there. */
function BrainsFolder({ storage, reload }: { storage: Storage; reload: () => Promise<void> }) {
  const { moving, say } = useApp();
  const { folder, elsewhere } = storage;

  const set = async (to: string | null) => {
    try { await api.setBrainsFolder(to); await reload(); } catch (e) { say(errorText(e)); }
  };
  const pick = async () => {
    const p = await open({ directory: true, multiple: false });
    if (typeof p === 'string') set(p);
  };
  const move = async () => {
    useApp.setState({ moving: 0 });
    try {
      await api.moveBrains((p) => useApp.setState({ moving: p }));
      say('Your brains have moved.');
    } catch (e) {
      say(errorText(e));
    } finally {
      useApp.setState({ moving: null });
      await reload();
      await useApp.getState().refresh();
    }
  };

  const many = elsewhere === 1 ? '1 brain is' : `${elsewhere} brains are`;
  return (
    <>
      <Row title="Keep brains in" hint={folder ?? 'LocalHeart’s own folder. Pick another to use a bigger disk.'}>
        <div style={{ display: 'flex', gap: 8 }}>
          {folder && <button className="ghost" disabled={moving !== null} onClick={() => set(null)}>Reset</button>}
          <button className="ghost" disabled={moving !== null} onClick={pick}>Change</button>
        </div>
      </Row>
      {(elsewhere > 0 || moving !== null) && (
        <Row title={moving !== null ? 'Moving your brains' : 'Bring your brains too?'}
          hint={moving !== null ? 'Keep LocalHeart open. You can still chat.' : `${many} still in the old folder. New ones go to the new one.`}>
          <button className="ghost" disabled={moving !== null} onClick={move}>{moving !== null ? `${Math.round(moving * 100)}%` : 'Move them'}</button>
        </Row>
      )}
    </>
  );
}

function Modes({ value, label, onPick }: { value: string; label: string; onPick: (m: 'auto' | 'on' | 'off') => void }) {
  return (
    <div className="set-seg" role="group" aria-label={label}>
      {MODES.map(([id, text]) => (
        <button key={id} className={value === id ? 'on' : ''} aria-pressed={value === id} onClick={() => onPick(id)}>{text}</button>
      ))}
    </div>
  );
}

/** "**Name.** text" with bold, and nothing else: notes are shown as plain text, never as HTML. */
function Note({ text }: { text: string }) {
  const parts = text.split(/\*\*(.+?)\*\*/g);
  return <li>{parts.map((p, i) => (i % 2 ? <b key={i}>{p}</b> : p))}</li>;
}

const when = (d: string) =>
  d ? new Date(`${d}T12:00:00`).toLocaleDateString(undefined, { day: 'numeric', month: 'short', year: 'numeric' }) : '';

function WhatsNew({ version }: { version: string }) {
  return (
    <div className="set-notes">
      {RELEASES.map((r, i) => (
        <section key={r.version} className="set-release rise" style={{ animationDelay: `${Math.min(i, 6) * 40}ms` }}>
          <header>
            <span className="mono set-ver">{r.version}</span>
            {r.version === version && <span className="badge mine">This version</span>}
            <span className="set-date">{when(r.date)}</span>
          </header>
          <ul>{r.items.map((t, j) => <Note key={j} text={t} />)}</ul>
        </section>
      ))}
      <button className="link" onClick={() => openUrl(`${REPO}/releases`)}>All releases on GitHub</button>
    </div>
  );
}

function QuickAsk() {
  const { say } = useApp();
  const [q, setQ] = useState<QuickInfo | null>(null);
  const load = () => api.quickInfo().then(setQ).catch(() => {});
  useEffect(() => { load(); }, []);
  if (!q) return null;
  const save = async (on: boolean, keys: string) => {
    setQ({ ...q, on, keys, problem: null });
    try { await api.setQuick(on, keys); } catch (e) { say(errorText(e)); }
    await load();
  };
  return (
    <section className="set-group rise" style={{ animationDelay: '60ms' }}>
      <h2 className="label">Quick Ask</h2>
      <Row title="Ask from any app" hint="A small pop-up for questions, summaries and rewrites. Works while LocalHeart is open.">
        <Switch on={q.on} label="Quick Ask" onClick={() => save(!q.on, q.keys)} />
      </Row>
      {q.on && (
        <Row title="Shortcut" hint={q.problem ?? undefined}>
          <div className="set-seg" role="group" aria-label="Shortcut">
            {q.options.map((k) => (
              <button key={k} className={q.keys === k ? 'on' : ''} aria-pressed={q.keys === k} onClick={() => save(true, k)}>{keyLabel(k)}</button>
            ))}
          </div>
        </Row>
      )}
      {q.on && (
        <Row title="Brain" hint={q.brain ? `${q.brain.name}. The one already awake, or your smallest.` : 'Get a brain first.'}>
          <button className="ghost" onClick={() => api.quickOpen()}>Try it</button>
        </Row>
      )}
    </section>
  );
}

const ALOUD: [Aloud, string][] = [['talk', 'When I talk'], ['always', 'Always'], ['never', 'Never']];

function VoiceGroup() {
  const { status, aloud, voice, speaking, check, remove, setAloud, setVoice, hush } = useVoice();
  useEffect(() => { check(); return hush; }, []);
  const mine = pick(status, voice);
  const speaks = !!status?.[mine.part]?.ready;
  const ready = status?.ears.ready && speaks;
  return (
    <section className="set-group rise" style={{ animationDelay: '80ms' }}>
      <h2 className="label">Voice</h2>
      <Row title="Read answers aloud">
        <div className="set-seg" role="group" aria-label="Read answers aloud">
          {ALOUD.map(([id, text]) => (
            <button key={id} className={aloud === id ? 'on' : ''} aria-pressed={aloud === id} onClick={() => setAloud(id)}>{text}</button>
          ))}
        </div>
      </Row>
      <Row title="Voice" hint={speaks ? 'Tap one to hear it.' : undefined}>
        <div className="set-seg" role="group" aria-label="Voice">
          {voices(status).map(({ id, name }) => (
            <button key={id} className={mine.id === id ? 'on' : ''} aria-pressed={mine.id === id} onClick={() => setVoice(id)}>
              {name}{speaking === 'sample' && mine.id === id && <i className="set-playing" aria-hidden="true" />}
            </button>
          ))}
        </div>
      </Row>
      <Row title="Talk and listen" hint={!status ? ' ' : status.used ? `Runs on this computer. ${gb(status.used)} GB.` : 'Runs on this computer. One download.'}>
        {status && (ready
          ? <Sure label="Remove" sure="Tap again to remove" onConfirm={remove} />
          : <button className="ghost" onClick={() => useVoice.setState({ sheet: 'talk', next: null, problem: '' })}>Get</button>)}
      </Row>
    </section>
  );
}

function General() {
  const { settings, hardware, activeId, startTour, refresh, say } = useApp();
  const [storage, setStorage] = useState<Storage | null>(null);
  const [pinFor, setPinFor] = useState<null | 'on' | 'off'>(null);
  const [pin, setPin] = useState('');
  const [age, setAge] = useState(settings?.familyAge ?? '10to12');
  const [pinError, setPinError] = useState('');
  const web = useWeb();
  const [theme, pickTheme] = useState<Theme>(savedTheme);

  useEffect(() => { api.storage().then(setStorage).catch(() => {}); }, []);
  if (!settings) return null;
  const fam = settings.family;

  const toggleOffline = async () => {
    await api.setOffline(!settings.offline);
    await refresh();
  };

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
    <>
      <section className="set-group rise">
        <h2 className="label">Appearance</h2>
        <Row title="Theme" hint={theme === 'auto' ? 'Follows your computer: dark or light.' : undefined}>
          <div className="set-seg" role="group" aria-label="Theme">
            {THEMES.map(([id, text]) => (
              <button key={id} className={theme === id ? 'on' : ''} aria-pressed={theme === id}
                onClick={() => { setTheme(id); pickTheme(id); }}>
                <i className={`set-swatch ${id}`} aria-hidden="true" />{text}
              </button>
            ))}
          </div>
        </Row>
      </section>

      <section className="set-group rise" style={{ animationDelay: '40ms' }}>
        <h2 className="label">Privacy</h2>
        <Row title="Offline mode" hint="Nothing leaves this computer. Search and downloads pause.">
          <Switch on={settings.offline} label="Offline mode" onClick={toggleOffline} />
        </Row>
        <Row title="Family mode" hint="Kid-safe answers, locked with a parent PIN.">
          <Switch on={fam} label="Family mode" onClick={() => { setPinFor(pinFor ? null : fam ? 'off' : 'on'); setPinError(''); setPin(''); }} />
        </Row>
        {pinFor && (
          <div className="pin rise">
            <label htmlFor="pin" style={{ fontSize: 14, fontWeight: 600 }}>
              {pinFor === 'off' ? 'Parent PIN to turn off' : settings.hasPin ? 'Parent PIN' : 'Choose a parent PIN (4 to 6 numbers)'}
            </label>
            <input id="pin" type="password" inputMode="numeric" autoFocus maxLength={6} value={pin}
              onChange={(e) => setPin(e.target.value.replace(/\D/g, ''))} onKeyDown={(e) => e.key === 'Enter' && pin.length >= 4 && submitPin()} />
            {pinFor === 'on' && (
              <div className="chips" role="group" aria-label="Age">
                {AGES.map(([id, label]) => (
                  <button key={id} className={`chip ${age === id ? 'on' : ''}`} aria-pressed={age === id} onClick={() => setAge(id)}>{label}</button>
                ))}
              </div>
            )}
            {pinError && <p className="error" role="alert">{pinError}</p>}
            <button className="btn" style={{ height: 44 }} disabled={pin.length < 4} onClick={submitPin}>
              {pinFor === 'on' ? 'Turn on' : 'Turn off'}
            </button>
            {pinFor === 'on' && <p className="muted" style={{ fontSize: 12 }}>No filter is perfect. Stay nearby for young children.</p>}
          </div>
        )}
      </section>

      {!fam && (
        <section className="set-group rise" style={{ animationDelay: '50ms' }}>
          <h2 className="label">Web search</h2>
          <Row title="Search the web" hint="Looks things up before answering. Your question leaves this computer.">
            <Switch on={web} label="Search the web" onClick={() => toggleWeb(!web)} />
          </Row>
          <WebKey />
        </section>
      )}

      <QuickAsk />

      <VoiceGroup />

      <section className="set-group rise" style={{ animationDelay: '120ms' }}>
        <h2 className="label">Your computer</h2>
        <Row title="Eco" hint="Cooler and quieter. Auto turns it on when on battery or hot.">
          <Modes value={settings.eco} label="Eco" onPick={async (m) => { await api.setEco(m); await refresh(); }} />
        </Row>
        <Row title="Safe mode" hint={`Keeps the AI off the graphics chip. Steadier, a little slower.${settings.safe === 'auto' ? ` Now ${hardware?.safe ? 'on' : 'off'}.` : ''}`}>
          <Modes value={settings.safe} label="Safe mode" onPick={async (m) => {
            await api.setSafe(m);
            useApp.setState({ hardware: await api.hardware() });
            await refresh();
          }} />
        </Row>
      </section>

      <section className="set-group rise" style={{ animationDelay: '160ms' }}>
        <h2 className="label">Storage</h2>
        <Row title="Brains" hint={storage ? `${gb(storage.brains)} GB · ${storage.count} ${storage.count === 1 ? 'brain' : 'brains'}` : ' '}>
          <button className="ghost" onClick={() => api.showDataFolder().catch((e) => say(errorText(e)))}>Show in folder</button>
        </Row>
        {!fam && storage && <BrainsFolder storage={storage} reload={() => api.storage().then(setStorage)} />}
        {!fam && (
          <>
            <Row title="Chats" hint="Every past chat on this computer.">
              <Sure label="Delete all" sure="Tap again to delete" onConfirm={async () => {
                try {
                  await api.clearChats();
                  useApp.setState({ conversations: [], convId: null, turns: [] });
                  say('All chats deleted.');
                } catch (e) { say(errorText(e)); }
              }} />
            </Row>
            <Row title="Everything" hint="Chats, brains, what you taught it and settings.">
              <Sure label="Clear all" sure="Tap again to clear" onConfirm={async () => {
                try { await api.clearAll(); location.reload(); } catch (e) { say(errorText(e)); }
              }} />
            </Row>
          </>
        )}
      </section>

      <section className="set-group rise" style={{ animationDelay: '200ms' }}>
        <h2 className="label">About</h2>
        <Row title={`LocalHeart ${settings.version}`} hint="Free and open source. MIT licence.">
          <button className="ghost" onClick={checkUpdates}>Check for updates</button>
        </Row>
        <div className="set-links">
          <button className="link" onClick={() => useApp.setState({ settingsTab: 'new' })}>What’s new</button>
          {activeId && <button className="link" onClick={startTour}>Take the tour</button>}
          <button className="link" onClick={() => openUrl(SITE)}>Website</button>
          <button className="link" onClick={() => openUrl(REPO)}>Source code</button>
          <button className="link" onClick={() => openUrl(`${REPO}/issues/new/choose`)}>Report a problem</button>
          <button className="link" onClick={async () => { await navigator.clipboard.writeText(await api.diagnostics()); say('Copied. Paste it into your bug report.'); }}>Copy diagnostics</button>
        </div>
      </section>
    </>
  );
}

export function Settings() {
  const { settings, settingsTab } = useApp();
  const tab = (t: 'general' | 'new') => useApp.setState({ settingsTab: t });
  return (
    <div className="screen scroll set">
      <div className="set-inner">
        <header className="set-head rise">
          <h1>{settingsTab === 'new' ? 'What’s new' : 'Settings'}</h1>
          <div className="set-seg" role="tablist" aria-label="Settings">
            <button role="tab" aria-selected={settingsTab === 'general'} className={settingsTab === 'general' ? 'on' : ''} onClick={() => tab('general')}>General</button>
            <button role="tab" aria-selected={settingsTab === 'new'} className={settingsTab === 'new' ? 'on' : ''} onClick={() => tab('new')}>What’s new</button>
          </div>
        </header>
        {settingsTab === 'new' ? <WhatsNew version={settings?.version ?? ''} /> : <General />}
      </div>
      <VoiceSheet />
    </div>
  );
}
