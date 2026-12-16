import { useEffect, useState } from 'react';
import { check, type Update } from '@tauri-apps/plugin-updater';
import { relaunch } from '@tauri-apps/plugin-process';
import { openUrl } from '@tauri-apps/plugin-opener';
import { api } from '../api';

const PAGE = 'https://git-ganesh123.github.io/LocalHeart/';

/** A quiet pill when a newer LocalHeart is out. One click updates and restarts. */
export function UpdatePill({ offline }: { offline: boolean }) {
  const [update, setUpdate] = useState<Update | null>(null);
  const [manual, setManual] = useState<string | null>(null); // newer version, but no in-app update for it
  const [pct, setPct] = useState<number | null>(null);
  const [failed, setFailed] = useState(false);
  const [hidden, setHidden] = useState(false);

  useEffect(() => {
    let gone = false;
    // Tells Tune's "Check for updates" what we found.
    const tell = (found: string) => window.dispatchEvent(new CustomEvent('lh-checked', { detail: found }));
    const run = (asked = false) => {
      if (offline && !asked) return;
      check()
        .then((u) => {
          if (gone) return;
          if (u) { setUpdate(u); setHidden(false); }
          tell(u ? u.version : '');
        })
        .catch(() =>
          api.checkUpdate()
            .then((v) => { if (gone) return; if (v) { setManual(v); setHidden(false); } tell(v ?? ''); })
            .catch(() => tell('error')),
        );
    };
    run();
    const t = setInterval(run, 6 * 3600 * 1000);
    const onAsk = () => run(true);
    window.addEventListener('lh-check', onAsk);
    return () => { gone = true; clearInterval(t); window.removeEventListener('lh-check', onAsk); };
  }, [offline]);

  if (hidden || (!update && !manual)) return null;
  const version = update?.version ?? manual;

  const go = async () => {
    if (!update || failed) return openUrl(PAGE);
    let total = 0, got = 0;
    setPct(0);
    try {
      await update.downloadAndInstall((e) => {
        if (e.event === 'Started') total = e.data.contentLength ?? 0;
        if (e.event === 'Progress') { got += e.data.chunkLength; if (total) setPct(Math.round((got / total) * 100)); }
        if (e.event === 'Finished') setPct(100);
      });
      await relaunch();
    } catch {
      setPct(null);
      setFailed(true);
    }
  };

  return (
    <div className="update-pill rise" role="status">
      <i />
      {pct !== null ? (
        <span>Updating · {pct}%</span>
      ) : (
        <>
          <span>{failed ? 'Update didn\u2019t finish' : `Version ${version} is here`}</span>
          <button onClick={go}>{failed || !update ? 'Download' : 'Update'}</button>
          <button className="x" aria-label="Later" onClick={() => setHidden(true)}>Later</button>
        </>
      )}
    </div>
  );
}
