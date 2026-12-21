import { api, errorText, gb } from '../api';
import { Heart } from '../components/Heart';
import { useApp } from '../store';
import { FunFact } from '../components/FunFact';

const C = 2 * Math.PI * 140;

function timeLeft(bytes: number, speed: number) {
  if (speed <= 0) return '';
  const s = bytes / speed;
  if (s < 60) return 'under a minute left';
  if (s < 3600) return `${Math.round(s / 60)} min left`;
  return `${(s / 3600).toFixed(1)} h left`;
}

export function Download() {
  const { downloadingId, models, progress, useModel, go } = useApp();
  const m = models.find((x) => x.id === downloadingId);
  if (!m) return <section className="screen center"><button className="ghost" onClick={() => go('pick')}>Back to brains</button></section>;

  const p = progress[m.id];
  const status = p?.status ?? m.status;
  const done = p?.done ?? m.done;
  const total = p?.total || m.size || 1;
  const frac = status === 'ready' ? 1 : Math.min(1, done / total);
  const pct = frac < 0.1 && frac > 0 ? (Math.floor(frac * 1000) / 10).toFixed(1) : String(Math.floor(frac * 100));
  const connecting = status === 'downloading' && done === 0;
  const busy = status === 'downloading' || status === 'verifying';

  const line =
    status === 'ready' ? `${m.name} is ready.` :
    status === 'verifying' ? 'Checking it arrived safely…' :
    status === 'paused' || status === 'failed' ? 'Paused.' :
    connecting ? 'Connecting…' :
    `${m.name} is moving in…`;

  return (
    <section className="screen center" style={{ gap: 40 }}>
      <div className="ring-wrap">
        <svg className="progress-ring" width="300" height="300" viewBox="0 0 300 300" aria-hidden="true">
          <circle cx="150" cy="150" r="140" fill="none" stroke="var(--line)" strokeWidth="3" />
          <circle cx="150" cy="150" r="140" fill="none" stroke={m.color} strokeWidth="3" strokeLinecap="round"
            strokeDasharray={C} strokeDashoffset={C * (1 - frac)} style={{ transition: 'stroke-dashoffset .4s' }} />
        </svg>
        <div style={{ transition: 'transform .4s', transform: `scale(${0.6 + frac * 0.4})` }}>
          <Heart size={190} color={m.color} mode={busy ? 'think' : 'idle'} ripple={status === 'ready'} />
        </div>
      </div>

      <div role="status" style={{ display: 'flex', flexDirection: 'column', gap: 12, alignItems: 'center' }}>
        <span className="pct">{pct}<small>%</small></span>
        <span style={{ fontSize: 17, color: 'var(--soft)' }}>{line}</span>
        <span className="mono muted" style={{ fontSize: 12 }}>
          {gb(done)} / {gb(total)} GB
          {status === 'downloading' && p?.speed ? ` · ${(p.speed / 1e6).toFixed(1)} MB/s · ${timeLeft(total - done, p.speed)}` : ''}
        </span>
      </div>

      {busy && <FunFact />}

      <div style={{ display: 'flex', gap: 10 }}>
        {status === 'ready' ? (
          <button className="btn rise" onClick={() => useModel(m.id)}>Say hi to {m.name}</button>
        ) : status === 'downloading' ? (
          <button className="ghost" onClick={() => api.pause(m.id)}>Pause</button>
        ) : status === 'paused' || status === 'failed' ? (
          <button className="btn" onClick={() => api.resume(m.id).catch((e) => useApp.getState().say(errorText(e)))}>Resume</button>
        ) : null}
        {status !== 'ready' && (
          <button className="ghost" onClick={async () => { await api.remove(m.id); await useApp.getState().refresh(); go('pick'); }}>Cancel</button>
        )}
      </div>
    </section>
  );
}
