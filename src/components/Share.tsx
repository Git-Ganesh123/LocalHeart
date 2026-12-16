import { open, save } from '@tauri-apps/plugin-dialog';
import { openUrl } from '@tauri-apps/plugin-opener';
import { useEffect, useState } from 'react';
import { api, errorText, gb, type LocalModel, type Offer, type Tune } from '../api';
import { useApp } from '../store';
import { Heart } from './Heart';
import { IconClose, IconDown } from './Icons';

const SITE = 'https://git-ganesh123.github.io/LocalHeart/';
const EMAIL = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;

function Sheet({ title, onClose, children }: { title: string; onClose: () => void; children: React.ReactNode }) {
  useEffect(() => {
    const esc = (e: KeyboardEvent) => e.key === 'Escape' && onClose();
    window.addEventListener('keydown', esc);
    return () => window.removeEventListener('keydown', esc);
  }, [onClose]);
  return (
    <div className="lh-sheet-wrap">
      <div className="scrim" onClick={onClose} />
      <div className="lh-sheet rise" role="dialog" aria-label={title}>
        <div className="drawer-head">
          <h2>{title}</h2>
          <button className="close" aria-label="Close" onClick={onClose}><IconClose /></button>
        </div>
        {children}
      </div>
    </div>
  );
}

/** Share a brain: a link (by email or copied) or a small .localheart file.
 *  It holds which model to get, never the model or anything personal. */
export function ShareSheet({ offer, mine, onClose }: { offer: Offer; mine?: LocalModel; onClose: () => void }) {
  const [withTune, setWithTune] = useState(true);
  const [email, setEmail] = useState('');
  const [shared, setShared] = useState<{ code: string; link: string } | null>(null);
  const [done, setDone] = useState('');
  const say = useApp((s) => s.say);
  // Share the exact file they have, if they have it.
  const pick = (mine && offer.files.find((f) => f.file === mine.file)) || offer.pick;

  useEffect(() => {
    api.shareBrain(offer, pick, withTune).then(setShared).catch((e) => say(errorText(e)));
  }, [offer.id, pick.file, withTune]);

  const mail = () => {
    if (!shared) return;
    const subject = `Try my AI brain: ${offer.name}`;
    const body = `I'm using ${offer.name} (${offer.real}) in LocalHeart, a free app that runs AI on your own computer.\n\nOpen this link to get the same brain:\n${shared.link}\n\nNo LocalHeart yet? It's free: ${SITE}`;
    openUrl(`mailto:${encodeURIComponent(email.trim())}?subject=${encodeURIComponent(subject)}&body=${encodeURIComponent(body)}`)
      .then(() => setDone('Opened your email app. Press send there.'))
      .catch(() => say('No email app found. Copy the link instead.'));
  };

  return (
    <Sheet title={`Share ${offer.name}`} onClose={onClose}>
      <div className="share-who">
        <Heart size={44} color={offer.color} mode="still" />
        <div><b>{offer.name}</b><small className="mono">{offer.real} · {pick.quant} · {gb(pick.size)} GB</small></div>
      </div>

      <button className={`switch-row ${withTune ? 'on' : ''}`} role="switch" aria-checked={withTune} onClick={() => setWithTune(!withTune)}>
        <span><b>Include my Tune settings</b><small>Personality and sliders</small></span>
        <span className="track"><i /></span>
      </button>

      <div className="field">
        <label htmlFor="friend" style={{ fontWeight: 600 }}>Friend's email</label>
        <div className="share-mail">
          <input id="friend" type="email" placeholder="friend@example.com" value={email} onChange={(e) => setEmail(e.target.value)}
            onKeyDown={(e) => e.key === 'Enter' && EMAIL.test(email.trim()) && mail()} />
          <button className="btn" style={{ height: 44 }} disabled={!shared || !EMAIL.test(email.trim())} onClick={mail}>Email it</button>
        </div>
      </div>

      <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
        <button className="ghost" disabled={!shared} onClick={async () => {
          await navigator.clipboard.writeText(shared!.link);
          setDone('Link copied.');
        }}>Copy link</button>
        <button className="ghost" disabled={!shared} onClick={async () => {
          const path = await save({ defaultPath: `${offer.name}.localheart`, filters: [{ name: 'LocalHeart brain', extensions: ['localheart'] }] });
          if (!path) return;
          try { await api.saveShare(path, shared!.code); setDone('Saved. Send the file any way you like.'); } catch (e) { say(errorText(e)); }
        }}>Save file</button>
      </div>
      {done && <p className="share-done" role="status">{done}</p>}
      <p className="hint muted" style={{ fontSize: 12 }}>Sends a link, not the brain. Your friend downloads it free from {offer.source === 'ollama' ? 'Ollama' : 'Hugging Face'}. Your chats and notes stay here.</p>
    </Sheet>
  );
}

const FIT = { great: 'Runs great', ok: 'Runs okay', big: 'Too big for this computer' };

/** Open a brain a friend shared: paste the link, or open the file. */
export function ImportSheet({ onClose, start = '' }: { onClose: () => void; start?: string }) {
  const { models, getModel, useModel, saveTune, settings } = useApp();
  const [text, setText] = useState(start);
  const [err, setErr] = useState('');
  const [got, setGot] = useState<{ offer: Offer; tune: Tune | null } | null>(null);
  const [useTune, setUseTune] = useState(true);

  const read = async (t: string) => {
    setErr('');
    if (!t.trim()) return;
    try { setGot(await api.openShare(t)); } catch (e) { setErr(errorText(e)); }
  };
  useEffect(() => { if (start) read(start); }, []);

  const file = async () => {
    const p = await open({ multiple: false, filters: [{ name: 'LocalHeart brain', extensions: ['localheart', 'json', 'txt'] }] });
    if (typeof p !== 'string') return;
    setErr('');
    try { setGot(await api.openShareFile(p)); } catch (e) { setErr(errorText(e)); }
  };

  const o = got?.offer;
  const have = o && models.find((m) => m.repo === o.repo && m.file === o.pick.file);

  const get = async () => {
    if (!o) return;
    if (got?.tune && useTune && !settings?.family) await saveTune(got.tune);
    onClose();
    if (have) return useModel(have.id);
    getModel(o, true);
  };

  return (
    <Sheet title="Open a shared brain" onClose={onClose}>
      {!o ? (
        <>
          <div className="field">
            <label htmlFor="code" style={{ fontWeight: 600 }}>Paste the link your friend sent</label>
            <textarea id="code" className="share-code" rows={3} autoFocus value={text} placeholder={`${SITE}import.html#lh1…`}
              onChange={(e) => setText(e.target.value)} onPaste={(e) => { const t = e.clipboardData.getData('text'); setTimeout(() => read(t), 0); }} />
          </div>
          {err && <p className="error" role="alert">{err}</p>}
          <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
            <button className="btn" style={{ height: 44 }} disabled={!text.trim()} onClick={() => read(text)}>Open</button>
            <button className="ghost" onClick={file}>Open a file</button>
          </div>
        </>
      ) : (
        <>
          <div className="share-who">
            <Heart size={56} color={o.color} />
            <div><b>{o.name}</b><small className="mono">{o.real} · {o.pick.quant} · {gb(o.pick.size)} GB</small></div>
          </div>
          <span className={`fit ${o.fit}`}><i />{FIT[o.fit as keyof typeof FIT]}</span>
          {o.summary && <p className="muted" style={{ fontSize: 14 }}>{o.summary}</p>}
          {got?.tune && !settings?.family && (
            <button className={`switch-row ${useTune ? 'on' : ''}`} role="switch" aria-checked={useTune} onClick={() => setUseTune(!useTune)}>
              <span><b>Use their Tune settings</b><small>Personality: {got.tune.preset}</small></span>
              <span className="track"><i /></span>
            </button>
          )}
          {o.restrictive && !have && (
            <p className="muted" style={{ fontSize: 12 }}>
              Getting it means you accept the {o.license}. <a href="#" onClick={(e) => { e.preventDefault(); openUrl(o.licenseUrl); }}>Read it</a>
            </p>
          )}
          {!o.curated && <p className="muted" style={{ fontSize: 12 }}>Not on LocalHeart's list. It comes straight from {o.repo}.</p>}
          <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
            <button className="btn" style={{ height: 48 }} disabled={o.fit === 'big' && !have} onClick={get}>
              {have ? `Chat with ${o.name}` : <><IconDown />Get {o.name} · {gb(o.pick.size)} GB</>}
            </button>
            <button className="ghost" onClick={() => { setGot(null); setText(''); }}>Back</button>
          </div>
        </>
      )}
    </Sheet>
  );
}
