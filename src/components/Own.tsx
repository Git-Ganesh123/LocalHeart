import { open } from '@tauri-apps/plugin-dialog';
import { useEffect, useRef, useState } from 'react';
import { api, errorText, gb, type FoundFile, type OwnFile } from '../api';
import { useApp } from '../store';
import { FIT, Fit } from './Fit';
import { Heart } from './Heart';
import { Sheet } from './Share';

/** Add a model that's already on this computer: LocalHeart finds it, or choose or drop its .gguf file. */
export function OwnSheet({ start }: { start: string | null }) {
  const { models, hardware, useModel, say } = useApp();
  const [path, setPath] = useState('');
  const [offer, setOffer] = useState<OwnFile | null>(null);
  const [err, setErr] = useState('');
  const [checking, setChecking] = useState(false);
  const [found, setFound] = useState<FoundFile[] | null>(null);
  const [looking, setLooking] = useState(false);
  /** The one from the list being added. */
  const [taking, setTaking] = useState<string | null>(null);
  const [adding, setAdding] = useState<number | null>(null);
  const showing = useRef(false);
  const latest = useRef('');
  const close = () => useApp.setState({ sheet: null, ownPath: null });

  useEffect(() => {
    showing.current = true;
    return () => { showing.current = false; };
  }, []);

  const check = async (p: string) => {
    latest.current = p;
    setErr('');
    setOffer(null);
    setPath(p);
    setChecking(true);
    try {
      const o = await api.checkFile(p);
      if (latest.current === p) setOffer(o);
    } catch (e) {
      if (latest.current === p) setErr(errorText(e));
    } finally {
      if (latest.current === p) setChecking(false);
    }
  };
  // Dropped on the window, before or while this is open.
  useEffect(() => { if (start && adding === null) check(start); }, [start]);

  const choose = async () => {
    const p = await open({ multiple: false, filters: [{ name: 'AI model', extensions: ['gguf'] }] });
    if (typeof p === 'string') check(p);
  };

  const find = async (folder: string | null = null) => {
    setErr('');
    setLooking(true);
    try {
      const list = await api.findFiles(folder);
      // One folder adds to what was found before.
      setFound((old) => (folder && old ? [...list, ...old.filter((o) => !list.some((x) => x.id === o.id))] : list));
      if (folder && !list.length) setErr('No new models in that folder.');
    } catch (e) {
      setErr(errorText(e));
    } finally {
      setLooking(false);
    }
  };

  const lookIn = async () => {
    const p = await open({ directory: true, multiple: false });
    if (typeof p === 'string') find(p);
  };

  const take = async (f: FoundFile) => {
    setErr('');
    setTaking(f.id);
    setAdding(0);
    try {
      const m = await api.addFile(f.path, f.repo, setAdding);
      await api.setOnboarded();
      await useApp.getState().refresh();
      if (!showing.current) say(`${m.name} is ready.`);
    } catch (e) {
      if (!showing.current) say(errorText(e));
      setErr(errorText(e));
    } finally {
      setTaking(null);
      setAdding(null);
    }
  };

  const have = offer && models.find((m) => m.id === offer.id);

  const add = async () => {
    if (!offer) return;
    if (have) { close(); return useModel(have.id); }
    setAdding(0);
    try {
      const m = await api.addFile(path, null, setAdding);
      await api.setOnboarded();
      await useApp.getState().refresh();
      // Closed while it was copying: don't pull them out of what they're doing.
      if (!showing.current) return say(`${m.name} is ready.`);
      close();
      useModel(m.id);
    } catch (e) {
      if (!showing.current) return say(errorText(e));
      setErr(errorText(e));
      setAdding(null);
    }
  };

  return (
    <Sheet title="Add your own brain" onClose={close}>
      {!offer ? (
        <>
          {!found ? (
            <p className="muted">Already have AI models? LocalHeart can find the ones from LM Studio, Ollama, Jan and your Downloads.</p>
          ) : found.length === 0 ? (
            <p className="muted">Nothing new found. If your models are somewhere else, show LocalHeart the folder.</p>
          ) : (
            <ul className="own-list scroll">
              {found.map((f) => {
                const got = models.some((m) => m.id === f.id);
                return (
                  <li key={f.id}>
                    <Heart size={32} color={f.color} mode="still" />
                    <span className="own-what">
                      <b title={f.path}>{f.name}</b>
                      <small>{f.from} · {gb(f.pick.size)} GB</small>
                      <small className={`fit ${f.fit}`}>{FIT[f.fit]}{!f.chats && f.fit !== 'big' && ' · may ramble'}</small>
                    </span>
                    {got ? (
                      <button className="ghost" onClick={() => { close(); useModel(f.id); }}>Chat</button>
                    ) : f.fit !== 'big' && (
                      <button className="ghost" aria-label={`Add ${f.name}`} disabled={adding !== null} onClick={() => take(f)}>
                        {taking !== f.id ? 'Add' : adding ? `${Math.round(adding * 100)}%` : 'Adding…'}
                      </button>
                    )}
                  </li>
                );
              })}
            </ul>
          )}
          {err && <p className="error" role="alert">{err}</p>}
          <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
            {!found ? (
              <button className="btn" style={{ height: 48 }} disabled={looking || checking} onClick={() => find()}>{looking ? 'Looking…' : 'Find my models'}</button>
            ) : (
              <button className="ghost" disabled={looking || adding !== null} onClick={lookIn}>{looking ? 'Looking…' : 'Look in a folder'}</button>
            )}
            <button className="ghost" style={found ? undefined : { height: 48 }} disabled={looking || checking || adding !== null} onClick={choose}>{checking ? 'Checking…' : 'Choose a file'}</button>
          </div>
          <p className="hint muted" style={{ fontSize: 12 }}>Your other apps keep their models. Nothing leaves this computer.</p>
        </>
      ) : (
        <>
          <div className="share-who">
            <Heart size={56} color={offer.color} />
            <div><b>{have ? have.name : offer.name}</b><small className="mono">{offer.pick.quant} · {gb(offer.pick.size)} GB</small></div>
          </div>
          <Fit o={offer} hw={hardware} />
          {!offer.chats && offer.fit !== 'big' && <p className="muted" style={{ fontSize: 14 }}>It may ramble. It doesn't look made for chatting.</p>}
          {err && <p className="error" role="alert">{err}</p>}
          <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
            <button className="btn" style={{ height: 48 }} disabled={adding !== null || (offer.fit === 'big' && !have)} onClick={add}>
              {have ? `Chat with ${have.name}` : adding === null ? `Add ${offer.name}` : adding > 0 ? `Copying… ${Math.round(adding * 100)}%` : 'Adding…'}
            </button>
            {adding === null && <button className="ghost" onClick={choose}>Choose another</button>}
          </div>
          {!have && offer.fit !== 'big' && <p className="hint muted" style={{ fontSize: 12 }}>Only add files from places you trust. It stays on this computer.</p>}
        </>
      )}
    </Sheet>
  );
}
