import { useCallback, useEffect, useRef, useState } from 'react';
import { isMac } from '../actions';
import { api, errorText, type QuickInfo, type QuickTask, type Said } from '../api';
import { Heart } from '../components/Heart';
import { IconStop, IconUp } from '../components/Icons';
import { Markdown } from '../components/Markdown';
import { refreshTheme } from '../theme';
import { HelpCard } from './Chat';

const TASKS: [Exclude<QuickTask, 'ask'>, string][] = [['sum', 'Sum up'], ['rewrite', 'Rewrite'], ['fix', 'Fix spelling']];
/** An answer left alone this long makes way for a fresh start. */
const FRESH_AFTER = 2 * 60_000;
const clip = (s: string) => { const t = s.replace(/\s+/g, ' ').trim(); return t.length > 80 ? `${t.slice(0, 80)}…` : t; };

/** The Quick Ask pop-up: one box, three buttons, one answer. */
export function Quick() {
  const [info, setInfo] = useState<QuickInfo | null>(null);
  const [text, setText] = useState('');
  const [turns, setTurns] = useState<Said[]>([]);
  const [asked, setAsked] = useState('');
  const [answer, setAnswer] = useState('');
  const [phase, setPhase] = useState<string | null>(null); // null: not working
  const [note, setNote] = useState('');
  const [help, setHelp] = useState(false);
  const [copied, setCopied] = useState(false);
  const box = useRef<HTMLTextAreaElement>(null);
  const run = useRef(0); // only the latest question may change the screen
  const touched = useRef(Date.now());
  const working = phase !== null;

  const reset = useCallback(() => {
    run.current++;
    setText(''); setTurns([]); setAsked(''); setAnswer(''); setPhase(null); setNote(''); setHelp(false);
  }, []);

  const opened = useCallback(() => {
    refreshTheme();
    if (Date.now() - touched.current > FRESH_AFTER) { api.quickStop(); reset(); }
    touched.current = Date.now();
    api.quickInfo().then(setInfo).catch(() => {});
    setTimeout(() => { box.current?.focus(); box.current?.select(); }, 30);
  }, [reset]);

  useEffect(() => {
    opened();
    const off = api.onQuickOpen(opened);
    return () => { off.then((f) => f()); };
  }, [opened]);

  useEffect(() => {
    const el = box.current;
    if (!el) return;
    el.style.height = 'auto';
    el.style.height = `${el.scrollHeight}px`;
  }, [text, info]);

  const close = () => { api.quickStop(); reset(); api.quickClose(); };

  const ask = async (task: QuickTask) => {
    if (working) return;
    let q = text.trim();
    const mine = ++run.current;
    if (!q && task === 'ask') return;
    if (!q) q = (await api.quickCopied()).trim();
    if (mine !== run.current) return;
    if (!q) return setNote('Copy some text first, or type it here.');
    const name = TASKS.find(([id]) => id === task)?.[1];
    const said = name ? `${name}: ${q}` : q;
    setNote(''); setHelp(false); setCopied(false); setText(''); setAnswer('');
    setAsked(name ? `${name} · ${clip(q)}` : clip(q));
    setPhase('');
    touched.current = Date.now();
    let reply = '';
    let cared = false;
    try {
      // A button works on its own text. A question follows on from the last one.
      await api.quickAsk(task, q, task === 'ask' ? turns.slice(-6) : [], (e) => {
        if (mine !== run.current) return;
        if (e.kind === 'phase') {
          setPhase(e.phase === 'engine' ? `Getting ready, first time only · ${Math.round((e.progress ?? 0) * 100)}%` : e.phase === 'waking' ? 'Waking up…' : '');
        } else if (e.kind === 'token') setAnswer((reply += e.text));
        else if (e.kind === 'replace') setAnswer((reply = e.text));
        else if (e.kind === 'help') { cared = true; setHelp(true); }
      });
    } catch (e) {
      if (mine === run.current) setNote(errorText(e));
    }
    if (mine !== run.current) return;
    setPhase(null);
    touched.current = Date.now();
    if (reply.trim() && !cared) setTurns((t) => [...t, { role: 'user', text: said }, { role: 'assistant', text: reply.trim() }]);
    box.current?.focus();
  };

  const copy = () => {
    navigator.clipboard.writeText(answer.trim());
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  };

  const onKey = (e: React.KeyboardEvent) => {
    if (e.key === 'Escape') { e.preventDefault(); close(); }
    else if (e.key === 'Enter' && !e.shiftKey && !e.nativeEvent.isComposing && e.target === box.current) { e.preventDefault(); ask('ask'); }
    else if ((isMac ? e.metaKey : e.ctrlKey) && TASKS[+e.key - 1]) { e.preventDefault(); ask(TASKS[+e.key - 1][0]); }
  };

  const color = info?.brain?.color;
  return (
    // Around the card the window is clear, so a click there closes it.
    <div className="qa" onKeyDown={onKey} onMouseDown={(e) => e.target === e.currentTarget && api.quickClose()}>
      <section className="qa-card" role="dialog" aria-label="Quick Ask">
        <div className="qa-top">
          <Heart size={26} color={color} mode={working ? 'think' : 'still'} />
          {info && !info.brain ? (
            <>
              <span className="qa-none" tabIndex={-1}>Pick a brain to start.</span>
              <button className="ghost" autoFocus onClick={() => api.quickContinue([])}>See brains</button>
            </>
          ) : (
            <>
              <textarea ref={box} rows={1} value={text} aria-label="Quick Ask" autoFocus spellCheck={false}
                placeholder={turns.length ? 'Ask a follow-up' : 'Ask anything'} onChange={(e) => { setText(e.target.value); setNote(''); }} />
              {working
                ? <button className="send stop" aria-label="Stop" onClick={() => api.quickStop()}><IconStop /></button>
                : <button className="send" aria-label="Ask" disabled={!text.trim()} onClick={() => ask('ask')}><IconUp /></button>}
            </>
          )}
        </div>

        {(asked || note) && (
          <div className="qa-out scroll" aria-live="polite">
            {asked && <p className="qa-asked">{asked}</p>}
            {help ? <HelpCard /> : answer ? <Markdown text={answer} caret={working} />
              : working && (phase ? <span className="phase">{phase}</span> : <span className="dots" aria-label="Thinking"><i /><i /><i /></span>)}
            {note && <p className="qa-note" role="alert">{note}</p>}
          </div>
        )}

        {info?.brain && (
          <div className="qa-foot">
            {TASKS.map(([id, label], i) => (
              <button key={id} className="chip" disabled={working} title={`${isMac ? '⌘' : 'Ctrl '}${i + 1}`} onClick={() => ask(id)}>{label}</button>
            ))}
            <span className="qa-gap" />
            {turns.length > 0 && !working ? (
              <>
                <button className="link" onClick={() => { api.quickContinue(turns); reset(); }}>Keep chatting</button>
                <button className="link qa-copy" onClick={copy}>{copied ? 'Copied' : 'Copy'}</button>
              </>
            ) : !working && <span className="qa-hint">Works on copied text</span>}
          </div>
        )}
      </section>
    </div>
  );
}
