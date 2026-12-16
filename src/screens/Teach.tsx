import { useEffect, useState } from 'react';
import { open } from '@tauri-apps/plugin-dialog';
import { api, errorText, type About, type Doc } from '../api';
import { IconClose } from '../components/Icons';
import { useApp } from '../store';

/** Teach it about me: a note, memories, and files it can look through. */
export function Teach() {
  const say = useApp((s) => s.say);
  const [about, setAbout] = useState<About | null>(null);
  const [note, setNote] = useState('');
  const [memory, setMemory] = useState('');
  const [docs, setDocs] = useState<Doc[]>([]);
  const [adding, setAdding] = useState(false);

  useEffect(() => {
    api.getAbout().then((a) => { setAbout(a); setNote(a.note); });
    api.listDocs().then(setDocs);
  }, []);
  if (!about) return null;

  const save = async (a: About) => {
    try { setAbout(await api.setAbout(a)); } catch (e) { say(errorText(e)); }
  };

  const addFiles = async () => {
    const picked = await open({ multiple: true, filters: [{ name: 'Documents', extensions: ['pdf', 'txt', 'md', 'csv', 'json', 'html'] }] });
    const paths = picked === null ? [] : Array.isArray(picked) ? picked : [picked];
    if (!paths.length) return;
    setAdding(true);
    try {
      const r = await api.addDocs(paths);
      setDocs(await api.listDocs());
      if (r.problems.length) say(r.problems[0]);
      else say(r.added.length === 1 ? `${r.added[0].name} added.` : `${r.added.length} files added.`);
    } catch (e) {
      say(errorText(e));
    } finally {
      setAdding(false);
    }
  };

  return (
    <aside className="drawer scroll teach" aria-label="Teach it about you">
      <div className="drawer-head">
        <h2>Teach it about you</h2>
        <button className="close" aria-label="Close" onClick={() => useApp.setState({ panel: null })}><IconClose /></button>
      </div>

      <div className="field">
        <label htmlFor="about-note" style={{ fontWeight: 600 }}>About you</label>
        <textarea id="about-note" rows={4} maxLength={1200} value={note} placeholder="I'm 15, I love football and I'm learning Spanish. Keep answers short."
          onChange={(e) => setNote(e.target.value)} onBlur={() => note !== about.note && save({ ...about, note })} />
        <p className="hint">Added to every chat. Stays on this computer.</p>
      </div>

      <div className="field">
        <span style={{ fontWeight: 600 }}>Memories</span>
        <form className="add-row" onSubmit={(e) => { e.preventDefault(); if (!memory.trim()) return; save({ ...about, memories: [...about.memories, memory] }); setMemory(''); }}>
          <input value={memory} maxLength={200} placeholder="My dog is called Milo" onChange={(e) => setMemory(e.target.value)} />
          <button className="ghost" disabled={!memory.trim()}>Remember</button>
        </form>
        {about.memories.length > 0 && (
          <ul className="list">
            {about.memories.map((m, i) => (
              <li key={i}><span>{m}</span><button aria-label={`Forget ${m}`} onClick={() => save({ ...about, memories: about.memories.filter((_, j) => j !== i) })}><IconClose /></button></li>
            ))}
          </ul>
        )}
      </div>

      <div className="field">
        <div className="row"><span style={{ fontWeight: 600 }}>Your files</span>{docs.length > 0 && <span className="val">{docs.length}</span>}</div>
        <p className="hint">It looks through these when you ask something they cover. PDF, text or Markdown.</p>
        <button className="ghost" style={{ alignSelf: 'flex-start' }} disabled={adding} onClick={addFiles}>{adding ? 'Reading…' : 'Add files'}</button>
        {docs.length > 0 && (
          <ul className="list">
            {docs.map((d) => (
              <li key={d.id}><span>{d.name}<small className="mono">{((n) => `${n} page${n > 1 ? "s" : ""}`)(Math.max(1, Math.round(d.chars / 6000)))}</small></span>
                <button aria-label={`Remove ${d.name}`} onClick={async () => { await api.removeDoc(d.id); setDocs(await api.listDocs()); }}><IconClose /></button></li>
            ))}
          </ul>
        )}
      </div>

      {docs.length > 0 && (
        <button className={`switch-row ${about.useFiles ? 'on' : ''}`} role="switch" aria-checked={about.useFiles}
          onClick={() => save({ ...about, useFiles: !about.useFiles })}>
          <span><b>Use my files in answers</b><small>Turn off to chat without them</small></span>
          <span className="track"><i /></span>
        </button>
      )}
    </aside>
  );
}
