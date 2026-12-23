import { openUrl } from '@tauri-apps/plugin-opener';
import { useMemo, useState } from 'react';
import { api, errorText, gb, type LocalModel, type Offer } from '../api';
import { Fit } from '../components/Fit';
import { Heart } from '../components/Heart';
import { ModelInfo } from '../components/ModelInfo';
import { ImportSheet, ShareSheet } from '../components/Share';
import { Sure } from '../components/Sure';
import { IconDown, IconSearch } from '../components/Icons';
import { ageOf, ageOfMine } from '../age';
import { useApp } from '../store';

const FILTERS = [
  ['foryou', 'For you'],
  ['chat', 'Chat'],
  ['homework', 'Homework'],
  ['coding', 'Coding'],
  ['stories', 'Stories'],
  ['mine', 'Yours'],
] as const;

export function Pick() {
  const { offers, models, settings, hardware, getModel, useModel, go } = useApp();
  const [info, setInfo] = useState(false);
  const [filter, setFilter] = useState<(typeof FILTERS)[number][0]>('foryou');
  const [query, setQuery] = useState('');
  const [results, setResults] = useState<Offer[] | null>(null);
  const [searching, setSearching] = useState(false);
  const [picked, setPicked] = useState<string | null>(null);
  const [accepted, setAccepted] = useState(false);
  const [showBig, setShowBig] = useState(false);
  const [sheet, setSheet] = useState<null | 'share' | 'import'>(null);

  const mineFor = (o: Offer): LocalModel | undefined =>
    models.find((m) => m.repo === o.repo && (m.catalogId === o.id || m.file === o.pick.file));

  const list = useMemo(() => {
    if (results) return results;
    let l = offers;
    if (filter === 'mine') l = offers.filter((o) => mineFor(o));
    else if (filter !== 'foryou') l = offers.filter((o) => o.goodFor.includes(filter));
    return [...l].sort((a, b) => Number(b.recommended) - Number(a.recommended) || Number(a.fit === 'big') - Number(b.fit === 'big'));
  }, [offers, models, filter, results]);

  // Brains that aren't in the catalogue: from search, or their own file.
  const extras = filter === 'mine' && !results ? models.filter((m) => !offers.some((o) => mineFor(o)?.id === m.id)) : [];

  // Too-big brains wait behind a button, so the list stays short.
  const fits = list.filter((o) => o.fit !== 'big' || mineFor(o));
  const bigs = list.filter((o) => o.fit === 'big' && !mineFor(o));
  const shown = showBig ? [...fits, ...bigs] : fits;
  const rescue = !!hardware && !results && filter === 'foryou' && (hardware.budgetGb < 2.5 || !offers.some((o) => o.fit === 'great'));

  const sel = list.find((o) => o.id === (picked ?? list.find((x) => x.recommended)?.id));
  const mine = sel && mineFor(sel);
  const extra = extras.find((m) => m.id === picked);

  const search = async () => {
    const q = query.trim();
    if (!q) return setResults(null);
    setSearching(true);
    try {
      const r = await api.search(q);
      setResults(r);
      setPicked(r.find((x) => x.fit !== 'big')?.id ?? null);
    } catch (e) {
      useApp.getState().say(errorText(e));
    } finally {
      setSearching(false);
    }
  };

  const act = () => {
    if (!sel) return;
    if (mine?.status === 'ready') return useModel(mine.id);
    if (mine) {
      useApp.setState({ downloadingId: mine.id });
      api.resume(mine.id).catch((e) => useApp.getState().say(errorText(e)));
      return go('download');
    }
    getModel(sel, accepted);
  };

  const needsAccept = !!sel && sel.restrictive && !mine && !accepted;

  return (
    <section className="screen pick scroll">
      <div className="pick-head rise">
        <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
          <h1>Pick a brain</h1>
          <p className="muted">Matched to your computer.</p>
        </div>
        <div style={{ display: 'flex', gap: 10, alignItems: 'center', flexWrap: 'wrap' }}>
        <button className="ghost" style={{ height: 44 }} onClick={() => setSheet('import')}>Open shared</button>
        {!settings?.family && (
          <button className="ghost" style={{ height: 44 }} onClick={() => useApp.setState({ sheet: 'own', ownPath: null })}>Add your own</button>
        )}
        {!settings?.family && (
          <label className="search">
            <IconSearch />
            <span className="sr">Search Hugging Face</span>
            <input
              value={query}
              placeholder={searching ? 'Searching…' : 'Search Hugging Face'}
              onChange={(e) => { setQuery(e.target.value); if (!e.target.value) setResults(null); }}
              onKeyDown={(e) => e.key === 'Enter' && search()}
            />
          </label>
        )}
        </div>
      </div>

      {results ? (
        <div className="chips rise">
          <button className="chip on" onClick={() => { setResults(null); setQuery(''); }}>“{query}” · Clear</button>
        </div>
      ) : (
        <div className="chips rise" role="group" aria-label="Filter" style={{ animationDelay: '.06s' }}>
          {FILTERS.map(([id, label]) => (
            <button key={id} className={`chip ${filter === id ? 'on' : ''}`} onClick={() => setFilter(id)}>{label}</button>
          ))}
        </div>
      )}

      {rescue && (
        <div className="rescue rise">
          <b>Older computer? Still works.</b>
          <span>Small brains fit here. Good for quick answers, short notes and rewording. Not for long essays, hard maths or big code.</span>
        </div>
      )}

      <div className="grid">
        {shown.map((o, i) => {
          const m = mineFor(o);
          return (
            <button
              key={o.id}
              className={`card rise ${sel?.id === o.id ? 'on' : ''}`}
              style={{ animationDelay: `${0.05 + Math.min(i, 12) * 0.04}s` }}
              disabled={o.fit === 'big' && !m}
              aria-pressed={sel?.id === o.id}
              onClick={() => { setPicked(o.id); setAccepted(false); }}
            >
              <div className="top">
                <Heart size={52} color={o.color} mode="still" />
                {m ? <span className="badge mine">{m.status === 'ready' ? 'YOURS' : 'PAUSED'}</span> : o.recommended && <span className="badge">TOP PICK</span>}
              </div>
              <div>
                <span className="name">{o.name}</span>
                <span className="tag">{o.tagline}</span>
              </div>
              <Fit o={o} hw={hardware} />
              <span className="age">{ageOf(o).text}</span>
              <div className="foot"><span>{o.real}</span><span>{gb(o.pick.size)} GB</span></div>
            </button>
          );
        })}
        {extras.map((m) => (
          <button key={m.id} className={`card ${extra?.id === m.id ? 'on' : ''}`} aria-pressed={extra?.id === m.id} onClick={() => setPicked(m.id)}>
            <div className="top"><Heart size={52} color={m.color} mode="still" /><span className="badge mine">{m.status === 'ready' ? 'YOURS' : 'PAUSED'}</span></div>
            <div><span className="name">{m.name}</span><span className="tag">{m.real}</span></div>
            {m.source !== 'file' && <span className="age">{ageOfMine(m, offers).text}</span>}
            <div className="foot"><span>{m.quant}</span><span>{gb(m.size)} GB</span></div>
          </button>
        ))}
        {bigs.length > 0 && (
          <button className="ghost more-big" onClick={() => setShowBig(!showBig)}>
            {showBig ? 'Hide the too-big ones' : `Show ${bigs.length} too big for this computer`}
          </button>
        )}
        {list.length === 0 && extras.length === 0 && (
          <p className="empty" style={{ gridColumn: '1 / -1' }}>
            {results ? 'Nothing found. Try another word.' : filter === 'mine' ? 'No brains yet. Pick one to get started.' : 'Nothing here yet.'}
          </p>
        )}
      </div>

      {sel && (
        <div className="dock">
          {info && <ModelInfo o={sel} mine={mine} hw={hardware} />}
          <div className="what">
            <span><b>{sel.name}</b> · {sel.real} · from {sel.source === 'ollama' ? 'Ollama' : 'Hugging Face'}</span>
            {sel.gated ? (
              <small>Needs approval on Hugging Face first. <a href="#" onClick={(e) => { e.preventDefault(); openUrl(sel.licenseUrl); }}>Open page</a></small>
            ) : sel.restrictive && !mine ? (
              <small>Uses the {sel.license} licence. <a href="#" onClick={(e) => { e.preventDefault(); openUrl(sel.licenseUrl); }}>Read it</a></small>
            ) : (
              <small className="mono">{sel.pick.quant} · {sel.license}</small>
            )}
          </div>
          <div className="acts">
            <button className={`ghost ${info ? 'on' : ''}`} aria-expanded={info} onClick={() => setInfo(!info)}>{info ? 'Hide details' : 'Details'}</button>
            {!sel.gated && <button className="ghost" onClick={() => setSheet('share')}>Share</button>}
            {mine && (
              <button className="ghost" onClick={async () => { await api.remove(mine.id); useApp.getState().refresh(); }}>Remove</button>
            )}
            {needsAccept ? (
              <button className="btn" disabled={sel.gated} onClick={() => { setAccepted(true); getModel(sel, true); }}>
                <IconDown />Accept & get · {gb(sel.pick.size)} GB
              </button>
            ) : (
              <button className="btn" disabled={sel.gated || (sel.fit === 'big' && !mine)} onClick={act}>
                {mine?.status === 'ready' ? `Chat with ${sel.name}` : mine ? `Continue ${sel.name}` : <><IconDown />Get {sel.name} · {gb(sel.pick.size)} GB</>}
              </button>
            )}
          </div>
        </div>
      )}
      {extra && (
        <div className="dock">
          <div className="what">
            <span><b>{extra.name}</b> · {extra.real}</span>
            <small className="mono">{extra.quant} · {extra.license}</small>
          </div>
          <div className="acts">
            <Sure label="Remove" sure="Tap again to remove" onConfirm={async () => { await api.remove(extra.id); await useApp.getState().refresh(); }} />
            <button className="btn" onClick={() => {
              if (extra.status === 'ready') return useModel(extra.id);
              useApp.setState({ downloadingId: extra.id });
              go('download');
            }}>{extra.status === 'ready' ? `Chat with ${extra.name}` : `Continue ${extra.name}`}</button>
          </div>
        </div>
      )}
      {sheet === 'share' && sel && <ShareSheet offer={sel} mine={mine} onClose={() => setSheet(null)} />}
      {sheet === 'import' && <ImportSheet onClose={() => setSheet(null)} />}
    </section>
  );
}
