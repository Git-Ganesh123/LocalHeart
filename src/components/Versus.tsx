import { useEffect, useRef, useState } from 'react';
import { api, errorText, type LocalModel } from '../api';
import { Heart } from './Heart';
import { IconClose, IconStop, IconUp } from './Icons';
import { Markdown } from './Markdown';

/** Brain vs brain: one question, two brains, answered one after the other
 *  (only one is ever in memory), then you pick the better answer.
 *  Nothing here is saved to History. */

type Side = { text: string; meta: string; state: 'wait' | 'waking' | 'thinking' | 'writing' | 'done' | 'error' };
type Round = { q: string; a: Side; b: Side; winner?: 'a' | 'b' | 'tie' };

const fresh = (): Side => ({ text: '', meta: '', state: 'wait' });
const tallyKey = (a: string, b: string) => `vs:${[a, b].sort().join(':')}`;

function readTally(a: string, b: string): Record<string, number> {
  try {
    return JSON.parse(localStorage.getItem(tallyKey(a, b)) ?? '{}');
  } catch {
    return {};
  }
}

function Col({ m, s }: { m: LocalModel; s: Side }) {
  const live = s.state === 'thinking' || s.state === 'writing' || s.state === 'waking';
  return (
    <div className={`vs-col ${s.state}`}>
      <div className="vs-name"><Heart size={22} color={m.color} mode={live ? 'think' : 'still'} />{m.name}</div>
      {s.text ? (
        <Markdown text={s.text} caret={s.state === 'writing'} />
      ) : (
        <span className="phase">
          {s.state === 'wait' ? 'Waits its turn' : s.state === 'waking' ? `Waking up ${m.name}…` : s.state === 'error' ? '' : 'Thinking…'}
        </span>
      )}
      {s.meta && <span className={`vs-meta ${s.state === 'error' ? 'err' : ''}`}>{s.meta}</span>}
    </div>
  );
}

export function Versus({ a, b, onExit }: { a: LocalModel; b: LocalModel; onExit: () => void }) {
  const [rounds, setRounds] = useState<Round[]>([]);
  const [text, setText] = useState('');
  const [running, setRunning] = useState(false);
  const [tally, setTally] = useState(() => readTally(a.id, b.id));
  const stopped = useRef(false);
  const end = useRef<HTMLDivElement>(null);

  useEffect(() => end.current?.scrollIntoView({ block: 'end' }), [rounds]);

  const patch = (i: number, side: 'a' | 'b', p: Partial<Side>) =>
    setRounds((r) => r.map((x, n) => (n === i ? { ...x, [side]: { ...x[side], ...p } } : x)));

  const ask = async (q: string) => {
    q = q.trim();
    if (!q || running) return;
    const i = rounds.length;
    setRounds((r) => [...r, { q, a: fresh(), b: fresh() }]);
    setText('');
    setRunning(true);
    stopped.current = false;
    for (const [side, m] of [['a', a], ['b', b]] as const) {
      if (stopped.current) break;
      let reply = '';
      patch(i, side, { state: 'thinking' });
      try {
        await api.send({ conversationId: null, modelId: m.id, text: q, ephemeral: true }, (e) => {
          if (e.kind === 'phase') patch(i, side, { state: e.phase === 'thinking' ? 'thinking' : 'waking' });
          else if (e.kind === 'token' || e.kind === 'replace') {
            reply = e.kind === 'token' ? reply + e.text : e.text;
            patch(i, side, { text: reply, state: 'writing' });
          } else if (e.kind === 'done') patch(i, side, { text: reply.trim(), meta: e.meta, state: 'done' });
        });
        patch(i, side, { state: 'done' });
      } catch (err) {
        patch(i, side, { text: reply, meta: errorText(err), state: 'error' });
      }
    }
    setRunning(false);
  };

  const pick = (i: number, w: 'a' | 'b' | 'tie') => {
    const keyOf = (x: 'a' | 'b' | 'tie') => (x === 'tie' ? 'tie' : x === 'a' ? a.id : b.id);
    const prev = rounds[i].winner;
    if (prev === w) return;
    setRounds((r) => r.map((x, n) => (n === i ? { ...x, winner: w } : x)));
    const t = readTally(a.id, b.id);
    if (prev) t[keyOf(prev)] = Math.max(0, (t[keyOf(prev)] ?? 0) - 1);
    t[keyOf(w)] = (t[keyOf(w)] ?? 0) + 1;
    localStorage.setItem(tallyKey(a.id, b.id), JSON.stringify(t));
    setTally(t);
  };

  const score = `${tally[a.id] ?? 0} – ${tally[b.id] ?? 0}`;

  return (
    <section className="screen">
      <header className="bar">
        <div className="pill vs-title">
          <Heart size={22} color={a.color} mode="still" />{a.name}
          <span className="mono muted">vs</span>
          <Heart size={22} color={b.color} mode="still" />{b.name}
          <span className="mono muted vs-score" title="Wins so far">{score}</span>
        </div>
        <button className="ghost" style={{ height: 36 }} onClick={onExit}><IconClose />Done</button>
      </header>

      <div className="thread scroll">
        <div className="vs-wrap">
          {rounds.length === 0 && (
            <div className="hello">
              <div className="lvs rise">
                <Heart size={84} color={a.color} />
                <span className="lvs-vs mono">vs</span>
                <Heart size={84} color={b.color} />
              </div>
              <h2 className="rise" style={{ animationDelay: '.08s' }}>Ask them both.</h2>
              <p className="ai-note rise" style={{ animationDelay: '.16s' }}>They answer one at a time. Nothing is saved.</p>
            </div>
          )}
          {rounds.map((r, i) => (
            <div className="vs-round rise" key={i}>
              <div className="msg-user">{r.q}</div>
              <div className="vs-grid">
                <Col m={a} s={r.a} />
                <Col m={b} s={r.b} />
              </div>
              {r.a.state === 'done' && r.b.state === 'done' && (
                <div className="vs-pick" role="group" aria-label="Which was better?">
                  <span className="muted">Which was better?</span>
                  <button className={`chip ${r.winner === 'a' ? 'on' : ''}`} onClick={() => pick(i, 'a')}>{a.name}</button>
                  <button className={`chip ${r.winner === 'tie' ? 'on' : ''}`} onClick={() => pick(i, 'tie')}>Tie</button>
                  <button className={`chip ${r.winner === 'b' ? 'on' : ''}`} onClick={() => pick(i, 'b')}>{b.name}</button>
                </div>
              )}
            </div>
          ))}
          <div ref={end} />
        </div>
      </div>

      <div className="composer">
        <div className="box">
          <label className="sr" htmlFor="vs-msg">Question for both</label>
          <textarea id="vs-msg" rows={1} value={text} autoFocus placeholder="Ask both brains"
            onChange={(e) => setText(e.target.value)}
            onKeyDown={(e) => { if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); ask(text); } }} />
          {running ? (
            <button className="send stop" aria-label="Stop" onClick={() => { stopped.current = true; api.stop(); }}><IconStop /></button>
          ) : (
            <button className="send" aria-label="Send" disabled={!text.trim()} onClick={() => ask(text)}><IconUp /></button>
          )}
        </div>
      </div>
    </section>
  );
}
