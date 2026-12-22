import { useEffect, useRef, useState } from 'react';
import { api } from '../api';
import { Heart } from '../components/Heart';
import { HeartHealth } from '../components/HeartHealth';
import { Versus } from '../components/Versus';
import { VoiceSheet, Wave } from '../components/Voice';
import { IconChevron, IconClose, IconGlobe, IconLock, IconMic, IconStop, IconUp } from '../components/Icons';
import { Markdown } from '../components/Markdown';
import { FunFact } from '../components/FunFact';
import { Sources, WebButton, WebLeftLine, toggleWeb, useWeb } from '../components/Web';
import { ageOfMine } from '../age';
import { useApp, type Turn } from '../store';
import { sendSpoken, useVoice } from '../voice';

const STARTERS: Record<string, string[]> = {
  friend: ["Explain black holes like I'm 8", 'Plan a picnic', 'Tell me a fun fact'],
  homework: ['Help me with fractions', 'How do plants make food?', 'Check my spelling'],
  stories: ['A dragon who is afraid of the dark', 'A robot learns to dance', 'A mystery at school'],
  ideas: ['Names for my cat', 'Rainy day activities', 'Science fair ideas'],
  precise: ['What is the capital of Peru?', 'How many bones are in the body?', 'Convert 5 miles to km'],
  code: ['Write a Python to-do list', 'Explain what an API is', 'Fix this JavaScript bug'],
};

export function HelpCard() {
  return (
    <div className="help-card rise" role="alert">
      <b>It sounds like things are hard right now.</b>
      <p>Please talk to a grown-up you trust, like a parent, teacher or school counsellor. You are not alone.</p>
      <p className="mono" style={{ fontSize: 13, color: 'var(--soft)' }}>
        Australia · Kids Helpline 1800 55 1800<br />
        USA · call or text 988<br />
        UK · Childline 0800 1111<br />
        Anywhere · findahelpline.com
      </p>
    </div>
  );
}

function Bot({ turn, color, at }: { turn: Turn; color: string; at: number }) {
  const [copied, setCopied] = useState(false);
  const reading = useVoice((v) => v.speaking === at);
  if (turn.help) return <HelpCard />;
  return (
    <div className="msg-bot rise">
      <Heart size={26} color={color} mode={reading ? 'think' : 'still'} />
      <div className="body">
        <Markdown text={turn.text} />
        {turn.web && <Sources web={turn.web} />}
        <div className="meta">
          {turn.meta && <span>{turn.meta}</span>}
          <button onClick={() => { navigator.clipboard.writeText(turn.text); setCopied(true); setTimeout(() => setCopied(false), 1500); }}>
            {copied ? 'Copied' : 'Copy'}
          </button>
          <button className={reading ? 'on' : ''} aria-pressed={reading} onClick={() => useVoice.getState().read(at, turn.text)}>
            {reading ? 'Stop' : 'Listen'}
          </button>
        </div>
      </div>
    </div>
  );
}

export function Chat() {
  const { offers, models, activeId, turns, busy, stream, error, settings, engineProgress, send, retry, go } = useApp();
  const [text, setText] = useState('');
  const end = useRef<HTMLDivElement>(null);
  const box = useRef<HTMLTextAreaElement>(null);
  const model = models.find((m) => m.id === activeId);
  const [vsId, setVsId] = useState<string | null>(null);
  const [picking, setPicking] = useState(false);
  const rivals = models.filter((m) => m.id !== activeId && m.status === 'ready' && (!settings?.family || m.family));
  const rival = models.find((m) => m.id === vsId);
  const mic = useVoice((v) => v.mic);
  const web = useWeb();

  // Ready to talk as soon as the chat opens; never listening once it's left.
  useEffect(() => {
    const quiet = () => { useVoice.getState().cancel(); useVoice.getState().hush(); };
    useVoice.getState().check();
    const off = api.onVoiceStop(quiet);
    return () => { off.then((f) => f()); quiet(); };
  }, []);
  // Esc closes the microphone, or stops the reading.
  useEffect(() => {
    const esc = (e: KeyboardEvent) => {
      if (e.key !== 'Escape') return;
      const v = useVoice.getState();
      if (v.mic !== 'off') v.cancel();
      else v.hush();
    };
    window.addEventListener('keydown', esc);
    return () => window.removeEventListener('keydown', esc);
  }, []);

  useEffect(() => {
    end.current?.scrollIntoView({ block: 'end' });
  }, [turns.length, stream, busy]);

  useEffect(() => {
    if (!busy) box.current?.focus();
  }, [busy, activeId, mic]);

  // Start the engine while they type, so the first reply comes sooner.
  useEffect(() => {
    if (activeId && model?.status === 'ready') api.warmUp(activeId).catch(() => {});
  }, [activeId, model?.status]);

  if (!model) {
    return (
      <section className="screen center" style={{ gap: 32 }}>
        <Heart size={120} ripple />
        <h2 style={{ fontSize: 34 }}>Pick a brain to chat with.</h2>
        <button className="btn" onClick={() => go('pick')}>See brains</button>
      </section>
    );
  }

  if (rival) return <Versus key={rival.id} a={model} b={rival} onExit={() => setVsId(null)} />;

  const submit = () => {
    if (!text.trim() || busy) return;
    send(text);
    setText('');
  };
  // With something already typed, add to it and let them send it themselves.
  const talk = () => useVoice.getState().listen((said) => {
    const typed = box.current?.value.trim();
    if (typed || useApp.getState().busy) setText(typed ? `${typed} ${said}` : said);
    else sendSpoken(said);
  });
  const preset = settings?.tune.preset ?? 'friend';
  const age = ageOfMine(model, offers);
  const empty = turns.length === 0 && !busy;

  return (
    <section className="screen">
      <header className="bar">
        <button className="pill" onClick={() => go('pick')} aria-label={`Brain: ${model.name}. Change`}>
          <Heart size={22} color={model.color} mode="still" />
          {model.name}
          <span className="mono muted" style={{ fontWeight: 400, fontSize: 12 }}>{model.real}</span>
          <IconChevron />
        </button>
        <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
          <div className="hh">
            <button className="hh-btn" disabled={!!busy} aria-expanded={picking} onClick={() => setPicking(!picking)}>
              <span className="mono" style={{ fontSize: 11 }}>VS</span>Compare
            </button>
            {picking && (
              <div className="hh-pop rise" role="dialog" aria-label="Compare with">
                {rivals.length ? (
                  <>
                    <span className="hh-note" style={{ marginTop: 0 }}>Compare {model.name} with</span>
                    {rivals.map((m) => (
                      <button key={m.id} className="vs-opt" onClick={() => { setPicking(false); setVsId(m.id); }}>
                        <Heart size={20} color={m.color} mode="still" />{m.name}<span className="mono muted">{m.real}</span>
                      </button>
                    ))}
                  </>
                ) : (
                  <>
                    <span className="hh-note" style={{ marginTop: 0 }}>Get a second brain to compare.</span>
                    <button className="ghost" style={{ height: 38 }} onClick={() => go('pick')}>See brains</button>
                  </>
                )}
              </div>
            )}
          </div>
          <HeartHealth color={model.color} busy={!!busy} />
          {web
            ? <span className="private web"><IconGlobe />Questions go to the web</span>
            : <span className="private"><IconLock />Stays on this computer</span>}
        </div>
      </header>

      <div className="thread scroll">
        <div className="col">
          {empty && (
            <div className="hello">
              <div className="rise"><Heart size={112} color={model.color} /></div>
              <h2 className="rise" style={{ animationDelay: '.08s' }}>Hi, I'm {model.name}.</h2>
              <div style={{ display: 'flex', flexWrap: 'wrap', justifyContent: 'center', gap: 10 }}>
                {(STARTERS[preset] ?? STARTERS.friend).map((s, i) => (
                  <button key={s} className="starter rise" style={{ animationDelay: `${0.16 + i * 0.06}s` }} onClick={() => send(s)}>
                    <i />{s}
                  </button>
                ))}
              </div>
              <p className={`age rise ${age.tone}`} style={{ animationDelay: '.34s' }}>
                <i />{age.text}{age.word && ` · ${age.word}`}
                {!web && !settings?.family && age.tone !== 'new' && <button className="link" onClick={() => toggleWeb(true)}>Search the web</button>}
              </p>
              <p className="ai-note rise" style={{ animationDelay: '.4s' }}>You're chatting with an AI. It can make mistakes.</p>
            </div>
          )}

          {turns.map((t, i) =>
            t.role === 'user' ? <div className="msg-user" key={i}>{t.text}</div> : <Bot key={i} at={i} turn={t} color={model.color} />,
          )}

          {busy && busy !== 'streaming' && (
            <>
            <div className="msg-bot" aria-live="polite">
              <Heart size={26} color={model.color} mode="think" />
              <div className="body" style={{ justifyContent: 'center' }}>
                {busy === 'searching' ? (
                  <span className="phase" role="status">Searching the web…</span>
                ) : busy === 'engine' ? (
                  <span className="phase">Getting the AI engine ready, first time only · {Math.round(engineProgress * 100)}%</span>
                ) : busy === 'waking' ? (
                  <span className="phase">Waking up {model.name}…</span>
                ) : (
                  <span className="dots" aria-label="Thinking"><i /><i /><i /></span>
                )}
              </div>
            </div>
            {(busy === 'engine' || busy === 'waking') && <FunFact />}
            </>
          )}
          {busy === 'streaming' && (
            <div className="msg-bot">
              <Heart size={26} color={model.color} mode="think" />
              <div className="body"><Markdown text={stream} caret /></div>
            </div>
          )}
          {error && (
            <div className="error-row rise" role="alert">
              <p className="error">{error}</p>
              {turns[turns.length - 1]?.role === 'user' && (
                <button className="ghost" onClick={retry}>Try again</button>
              )}
            </div>
          )}
          <div ref={end} />
        </div>
      </div>

      <div className="composer">
        <div className={`box ${mic !== 'off' ? 'hearing' : ''}`}>
          {mic !== 'off' && <Wave />}
          <label className="sr" htmlFor="msg">Message</label>
          <textarea
            id="msg"
            ref={box}
            rows={1}
            value={text}
            placeholder={`Ask ${model.name} anything`}
            onChange={(e) => {
              setText(e.target.value);
              e.target.style.height = 'auto';
              e.target.style.height = `${e.target.scrollHeight}px`;
            }}
            onKeyDown={(e) => {
              if (e.key === 'Enter' && !e.shiftKey) {
                e.preventDefault();
                submit();
              }
            }}
          />
          {busy ? (
            <button className="send stop" aria-label="Stop" onClick={() => { api.stop(); useVoice.getState().hush(); }}><IconStop /></button>
          ) : mic !== 'off' ? (
            <>
              <button className="mic" aria-label="Cancel" onClick={() => useVoice.getState().cancel()}><IconClose /></button>
              <button className="send" aria-label="Done talking" disabled={mic !== 'on'} onClick={() => useVoice.getState().finish()}><IconUp /></button>
            </>
          ) : (
            <>
              <WebButton busy={!!busy} name={empty && !text} />
              <button className="mic" aria-label="Talk" onClick={talk}><IconMic /></button>
              <button className="send" aria-label="Send" disabled={!text.trim()} onClick={submit}><IconUp /></button>
            </>
          )}
        </div>
        <WebLeftLine />
      </div>
      <VoiceSheet />
    </section>
  );
}
