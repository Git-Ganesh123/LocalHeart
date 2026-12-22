import { openUrl } from '@tauri-apps/plugin-opener';
import { useState } from 'react';
import { api, errorText, type Looked } from '../api';
import { useApp } from '../store';
import { IconGlobe } from './Icons';
import { Sheet } from './Share';

const SEEN = 'lh-web-seen';

/** On for the next question: switched on, and nothing else in the way. */
export const useWeb = () => useApp(({ settings: s }) => !!s?.web.on && !s.offline && !s.family);

/** Turns web search on or off. The first time, it says how it works before anything is sent. */
export async function toggleWeb(on: boolean, agreed = false) {
  const { settings, say, refresh } = useApp.getState();
  if (!settings) return;
  if (on && settings.offline) return say('Offline mode is on. Turn it off to search the web.');
  if (on && !agreed && !localStorage.getItem(SEEN)) return useApp.setState({ sheet: 'web' });
  try {
    await api.setWeb(on);
    if (on) localStorage.setItem(SEEN, '1');
  } catch (e) {
    say(errorText(e));
  }
  useApp.setState({ sheet: null });
  await refresh();
}

/** Paste a key from a search service. It goes to the app's core and never comes back here. */
function KeyForm({ label, onSaved }: { label: string; onSaved: () => void | Promise<void> }) {
  const [key, setKey] = useState('');
  const [problem, setProblem] = useState('');
  const save = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      await api.setWebKey(key);
      await useApp.getState().refresh();
      await onSaved();
    } catch (x) { setProblem(errorText(x)); }
  };
  return (
    <form className="web-key" onSubmit={save}>
      <label htmlFor="web-key">Paste your free search key</label>
      <div>
        <input id="web-key" type="password" autoComplete="off" spellCheck={false} placeholder="keen_…" value={key}
          onChange={(e) => { setKey(e.target.value); setProblem(''); }} />
        <button className="btn" disabled={!key.trim()}>{label}</button>
      </div>
      {problem && <p className="error" role="alert">{problem}</p>}
      <p>
        No key yet? <button type="button" className="link" onClick={() => openUrl('https://app.keenable.ai/console/api-keys')}>Get one from Keenable</button>
        {' '}or <button type="button" className="link" onClick={() => openUrl('https://app.tavily.com')}>Tavily</button>.
        Free every month, no card needed. The key stays on this computer.
      </p>
    </form>
  );
}

export function WebSheet() {
  const own = useApp((s) => s.settings?.web.own);
  return (
    <Sheet title="Search the web" onClose={() => useApp.setState({ sheet: null })}>
      <p className="muted">Your AI learned everything some time ago. This lets it look things up first.</p>
      <dl className="web-how">
        <div><dt>What goes out</dt><dd>Your question, and the one before it if you’re following up. It goes to {own ?? 'the search service you pick'} or Wikipedia, who may keep it.</dd></div>
        <div><dt>What stays here</dt><dd>Your AI, the rest of the chat, your files and memories.</dd></div>
        <div><dt>Good to know</dt><dd>Smaller brains can misread a page. Check the sources under each answer.</dd></div>
      </dl>
      {own ? (
        <button className="btn" style={{ height: 48 }} onClick={() => toggleWeb(true, true)}>Turn on</button>
      ) : (
        <>
          <KeyForm label="Turn on" onSaved={() => toggleWeb(true, true)} />
          <button className="link web-wiki" onClick={() => toggleWeb(true, true)}>Skip, and use only Wikipedia</button>
        </>
      )}
    </Sheet>
  );
}

const host = (url: string) => {
  try { return new URL(url).hostname.replace(/^www\./, ''); } catch { return url; }
};

/** The pages behind an answer. These links come from the search, never from the AI's own words. */
export function Sources({ web }: { web: Looked }) {
  return (
    <div className="web-src">
      {web.note && <span className="web-note">{web.note}</span>}
      {web.sources.length > 0 && (
        <ol aria-label={`Found with ${web.by}`}>
          {web.sources.map((s, i) => (
            <li key={i}>
              <button title={`${s.title}\n${s.url}`} onClick={() => openUrl(s.url)}><b>{i + 1}</b>{host(s.url)}</button>
            </li>
          ))}
        </ol>
      )}
      {web.sources.length > 0 && <span className="web-by" title={web.query}>Searched with {web.by}: “{web.query}”</span>}
    </div>
  );
}

/** The switch by the message box. */
export function WebButton({ busy }: { busy: boolean }) {
  const on = useWeb();
  const family = useApp((s) => s.settings?.family);
  if (family) return null;
  return (
    <button className={`mic web-btn ${on ? 'on' : ''}`} aria-pressed={on} disabled={busy}
      aria-label="Search the web" title={on ? 'Web search is on' : 'Search the web'} onClick={() => toggleWeb(!on)}>
      <IconGlobe />{on && <span>Web</span>}
    </button>
  );
}

/** Your search key, for Settings. */
export function WebKey() {
  const { settings, say, refresh } = useApp();
  const [open, setOpen] = useState(false);
  const own = settings?.web.own;
  const remove = async () => {
    try { await api.setWebKey(''); await refresh(); say('Key removed.'); } catch (e) { say(errorText(e)); }
  };
  return (
    <>
      <div className="set-row">
        <div className="set-text">
          <b>Search key</b>
          <small>{own ? `Searching with your ${own} key.` : 'Searches only Wikipedia until you add a free key.'}</small>
        </div>
        <div className="set-ctl">
          {own
            ? <button className="ghost" onClick={remove}>Remove</button>
            : <button className="ghost" aria-expanded={open} onClick={() => setOpen(!open)}>{open ? 'Cancel' : 'Add key'}</button>}
        </div>
      </div>
      {open && !own && <KeyForm label="Save" onSaved={() => { setOpen(false); say('Key saved on this computer.'); }} />}
    </>
  );
}
