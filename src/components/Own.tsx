import { open } from '@tauri-apps/plugin-dialog';
import { useEffect, useRef, useState } from 'react';
import { api, errorText, gb, type Offer } from '../api';
import { useApp } from '../store';
import { Fit } from './Fit';
import { Heart } from './Heart';
import { Sheet } from './Share';

/** Add a .gguf model file from anywhere: choose it or drop it, see if it fits, add it. */
export function OwnSheet({ start }: { start: string | null }) {
  const { models, hardware, useModel, say } = useApp();
  const [path, setPath] = useState('');
  const [offer, setOffer] = useState<Offer & { chats: boolean } | null>(null);
  const [err, setErr] = useState('');
  const [checking, setChecking] = useState(false);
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

  const have = offer && models.find((m) => m.id === offer.id);

  const add = async () => {
    if (!offer) return;
    if (have) { close(); return useModel(have.id); }
    setAdding(0);
    try {
      const m = await api.addFile(path, setAdding);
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
          <p className="muted">Got an AI model from somewhere else? Choose its .gguf file, or drop it here.</p>
          {err && <p className="error" role="alert">{err}</p>}
          <button className="btn" style={{ height: 48, alignSelf: 'flex-start' }} disabled={checking} onClick={choose}>{checking ? 'Checking…' : 'Choose file'}</button>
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
