import { openUrl } from '@tauri-apps/plugin-opener';
import { useEffect, useState } from 'react';
import { api, errorText, type Looked, type WebService } from '../api';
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

/** Where to get a key, and where to add searches. */
const SERVICES: Record<WebService, { hint: string; key: string; topUp: string }> = {
  Keenable: {
    hint: '100,000 free searches a month. No card needed.',
    key: 'https://app.keenable.ai/console/api-keys',
    topUp: 'https://app.keenable.ai/console/billing?tab=add',
  },
  Tavily: {
    hint: '1,000 free searches a month. No card needed.',
    key: 'https://app.tavily.com',
    topUp: 'https://app.tavily.com',
  },
  Parallel: {
    hint: 'About 5,000 free searches a month.',
    key: 'https://platform.parallel.ai',
    topUp: 'https://platform.parallel.ai/settings?tab=billing',
  },
};
const NAMES = Object.keys(SERVICES) as WebService[];

/** Pick a service, get its key, paste it in. The key goes to the app's core and never comes back here. */
function KeyForm({ label, onSaved }: { label: string; onSaved: () => void | Promise<void> }) {
  const [service, setService] = useState<WebService>('Keenable');
  const [key, setKey] = useState('');
  const [problem, setProblem] = useState('');
  const save = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      await api.setWebKey(key, service);
      await useApp.getState().refresh();
      await onSaved();
    } catch (x) { setProblem(errorText(x)); }
  };
  return (
    <form className="web-key" onSubmit={save}>
      <div className="set-seg" role="group" aria-label="Search service">
        {NAMES.map((n) => (
          <button key={n} type="button" className={service === n ? 'on' : ''} aria-pressed={service === n}
            onClick={() => { setService(n); setProblem(''); }}>{n}</button>
        ))}
      </div>
      <div className="web-get">
        <p>{SERVICES[service].hint}</p>
        <button type="button" className="ghost" onClick={() => openUrl(SERVICES[service].key)}>Get a key</button>
      </div>
      {service === 'Parallel' && (
        <p className="web-card">
          <b>This one can charge you.</b> Parallel wants a card for its free amount, and bills it after that.
          LocalHeart stops first, and asks before going on. Parallel may also train its AI on your questions.
        </p>
      )}
      <div className="web-paste">
        <input type="password" autoComplete="off" spellCheck={false} aria-label={`${service} key`} placeholder={`Paste your ${service} key`} value={key}
          onChange={(e) => { setKey(e.target.value); setProblem(''); }} />
        <button className="btn" disabled={!key.trim()}>{label}</button>
      </div>
      {problem && <p className="error" role="alert">{problem}</p>}
    </form>
  );
}

const num = (n: number) => n.toLocaleString();

/** What to say about the searches left, and how worried to be. */
function useLeft() {
  const own = useApp((s) => s.settings?.web.own);
  const l = useApp((s) => s.webLeft);
  const bad = useApp((s) => s.webBad);
  const on = useWeb();
  if (!on || !own) return null;
  if (bad) return { own, tone: 'out', part: 0, held: false, text: `Your ${own} key didn’t work.` };
  if (!l) return null;
  const part = l.total ? l.left / l.total : 0;
  if (l.left > 0) {
    const low = l.left <= Math.min(l.total * 0.1, 500);
    return { own, tone: low ? 'low' : 'ok', part, held: false, text: `${l.counted ? 'About ' : ''}${num(l.left)} ${l.left === 1 ? 'search' : 'searches'} left` };
  }
  if (l.paid) return { own, tone: 'low', part, held: false, text: `Past the free amount: about $${(l.over / 1000).toFixed(2)} on your card this month` };
  return { own, tone: 'out', part, held: l.counted, text: 'Out of searches. Using Wikipedia.' };
}

const topUp = (own: WebService) => openUrl(SERVICES[own].topUp);
const openSheet = () => useApp.setState({ sheet: 'web' });

function Meter({ part, tone }: { part: number; tone: string }) {
  return <span className={`web-meter ${tone}`} aria-hidden="true"><i style={{ width: `${part > 0 ? Math.max(part * 100, 3) : 0}%` }} /></span>;
}

/** Under the message box: searches left on their key, and what to do when they run low. */
export function WebLeftLine() {
  const l = useLeft();
  const bad = useApp((s) => s.webBad);
  const paid = useApp((s) => !!s.webLeft?.paid && s.webLeft.left === 0);
  if (!l) return null;
  return (
    <div className={`web-line ${l.tone}`} role="status">
      <button onClick={openSheet} title={`Your ${l.own} key`}><Meter {...l} />{l.text}</button>
      {l.tone !== 'ok' && (
        bad || l.held || paid
          ? <button className="link" onClick={openSheet}>{bad ? 'Fix' : paid ? 'Change' : 'Keep going?'}</button>
          : <button className="link" onClick={() => topUp(l.own)}>{l.tone === 'low' ? 'Running low? Top up' : 'Top up'}</button>
      )}
    </div>
  );
}

/** The home of web search: what it does, the switch, and one key for every brain. */
export function WebSheet() {
  const own = useApp((s) => s.settings?.web.own);
  const on = useWeb();
  const [seen] = useState(() => !!localStorage.getItem(SEEN));
  const how = (
    <dl className="web-how">
      <div><dt>What goes out</dt><dd>Your question, and the one before it if you’re following up. It goes to {own ?? 'the search service you pick'} or Wikipedia, who may keep it.</dd></div>
      <div><dt>What stays here</dt><dd>Your AI, your key, the rest of the chat, your files and memories.</dd></div>
      <div><dt>Good to know</dt><dd>Smaller brains can misread a page. Check the sources under each answer.</dd></div>
    </dl>
  );
  const first = !seen && !on;
  return (
    <Sheet title="Search the web" onClose={() => useApp.setState({ sheet: null })}>
      <p className="muted">Your AI learned everything some time ago. This lets it look things up first. Set it up once, and every brain can use it.</p>
      {first ? (
        <>
          {how}
          {own ? (
            <button className="btn" style={{ height: 48 }} onClick={() => toggleWeb(true, true)}>Turn on</button>
          ) : (
            <>
              <KeyForm label="Turn on" onSaved={() => toggleWeb(true, true)} />
              <button className="link web-wiki" onClick={() => toggleWeb(true, true)}>Skip, and use only Wikipedia</button>
            </>
          )}
        </>
      ) : (
        <>
          <button className={on ? 'ghost web-off' : 'btn'} style={{ height: 48 }} onClick={() => toggleWeb(!on, true)}>{on ? 'Turn off' : 'Turn on'}</button>
          <div><WebKey /></div>
          <details className="web-more"><summary>How it works</summary>{how}</details>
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
export function WebButton({ busy, name }: { busy: boolean; name: boolean }) {
  const on = useWeb();
  const family = useApp((s) => s.settings?.family);
  if (family) return null;
  return (
    <button className={`mic web-btn ${on || name ? 'wide' : ''} ${on ? 'on' : ''}`} aria-pressed={on} disabled={busy}
      aria-label="Search the web" title={on ? 'Web search is on' : 'Search the web'} onClick={() => toggleWeb(!on)}>
      <IconGlobe />{(on || name) && <span>{name ? 'Search the web' : 'Web'}</span>}
    </button>
  );
}

/** Your search key and what is left on it, for Settings and the web sheet. */
export function WebKey() {
  const { settings, say, refresh, webLeft, webBad, checkLeft } = useApp();
  const [open, setOpen] = useState(false);
  const own = settings?.web.own;
  const l = useLeft();
  // They may have just topped up in the browser.
  useEffect(() => {
    const look = () => { checkLeft(); };
    look();
    window.addEventListener('focus', look);
    return () => window.removeEventListener('focus', look);
  }, [checkLeft]);
  const remove = async () => {
    try { await api.setWebKey(''); await refresh(); say('Key removed.'); } catch (e) { say(errorText(e)); }
  };
  const pay = async (paid: boolean) => {
    try { await api.setWebPaid(paid); await checkLeft(); } catch (e) { say(errorText(e)); }
  };
  return (
    <>
      <div className="set-row">
        <div className="set-text">
          <b>{own ? `${own} key` : 'Search key'}</b>
          <small>{own ? 'One key for every brain.' : 'Searches only Wikipedia until you add a free key.'}</small>
        </div>
        <div className="set-ctl">
          {own
            ? <button className="ghost" onClick={remove}>Remove</button>
            : <button className="ghost" aria-expanded={open} onClick={() => setOpen(!open)}>{open ? 'Cancel' : 'Add key'}</button>}
        </div>
      </div>
      {own && (
        <div className={`web-left ${l?.tone ?? ''}`}>
          {l && !webBad && <Meter {...l} />}
          <div>
            <span role="status">{l?.text ?? (settings?.web.on ? `See what’s left at ${own}.` : 'Turn on web search to see what’s left.')}</span>
            {webBad
              ? <button className="ghost" onClick={() => openUrl(SERVICES[own].key)}>Get a new key</button>
              : <button className="ghost" onClick={() => topUp(own)}>Top up</button>}
          </div>
          {own !== 'Parallel' && l && !webBad && <small>Free searches come back every month.</small>}
          {own === 'Parallel' && webLeft && (
            <small>
              Counted on this computer, as Parallel doesn’t tell apps.{' '}
              {webLeft.paid
                ? <>Your card pays past the free amount. <button className="link" onClick={() => pay(false)}>Stop at the free amount</button></>
                : webLeft.left > 0
                  ? 'It stops before your card is charged.'
                  : <>Free searches come back next month. <button className="link" onClick={() => pay(true)}>Keep going, about $1 per 1,000 on my card</button></>}
            </small>
          )}
        </div>
      )}
      {open && !own && <KeyForm label="Save" onSaved={() => { setOpen(false); say('Key saved on this computer.'); }} />}
    </>
  );
}
