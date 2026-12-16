import { useEffect, useRef, useState } from 'react';
import { api, type Vitals } from '../api';

/** The heart in the chat header: it beats faster and glows warmer the
 *  harder the AI is working this computer. Tap it for the numbers. */

const WORD: Record<Vitals['level'], string> = {
  rest: 'Resting',
  calm: 'Relaxed',
  busy: 'Busy',
  strained: 'Working hard',
};

const PATH =
  'M50 89C50 89 5 62 5 31C5 15 17 4 31 4C40 4 47 9 50 17C53 9 60 4 69 4C83 4 95 15 95 31C95 62 50 89 50 89Z';

export function HeartHealth({ color, busy }: { color: string; busy: boolean }) {
  const [v, setV] = useState<Vitals | null>(null);
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);

  useEffect(() => {
    let live = true;
    const tick = () => document.documentElement.classList.contains('paused') ? undefined : api.vitals().then((x) => live && setV(x)).catch(() => {});
    tick();
    const t = setInterval(tick, 1500);
    return () => { live = false; clearInterval(t); };
  }, []);

  useEffect(() => {
    if (!open) return;
    const close = (e: MouseEvent) => { if (!box.current?.contains(e.target as Node)) setOpen(false); };
    window.addEventListener('mousedown', close);
    return () => window.removeEventListener('mousedown', close);
  }, [open]);

  // While it writes, a calm reading still shows as busy for a lively beat.
  const level = v ? (busy && v.level === 'calm' ? 'busy' : v.level) : 'rest';
  const tint = level === 'strained' ? '#FF5A4D' : level === 'busy' ? '#FFB36B' : color;

  return (
    <div className="hh" ref={box}>
      <button className={`hh-btn hh-${level}`} onClick={() => setOpen(!open)} aria-expanded={open} aria-label={`Heart health: ${WORD[level]}`}>
        <svg viewBox="0 0 100 92" width="16" height="15" style={{ filter: `drop-shadow(0 0 6px ${tint}aa)` }}>
          <path d={PATH} fill={tint} />
        </svg>
        <span>{WORD[level]}</span>
        {v?.eco && <span className="hh-eco">Eco</span>}
      </button>
      {open && v && (
        <div className="hh-pop rise" role="dialog" aria-label="Heart health">
          <div className="hh-row"><span>AI memory</span><b className="mono">{v.aiGb ? `${v.aiGb} GB` : 'Not loaded'}</b></div>
          <div className="hh-row"><span>Processor</span><b className="mono">{Math.round(v.cpu)}%</b></div>
          <div className="hh-row"><span>Left for your apps</span><b className="mono">{v.freeGb} GB</b></div>
          {v.battery != null && (
            <div className="hh-row"><span>Battery</span><b className="mono">{v.battery}%{v.onBattery ? '' : ' · plugged in'}</b></div>
          )}
          <p className="hh-note">
            {level === 'strained'
              ? 'Your computer is tight. Close a few apps or pick a smaller brain.'
              : v.eco
                ? `Eco is on${v.hot ? ' (running warm)' : v.onBattery ? ' (on battery)' : ''}. Shorter answers, quieter fan.`
                : 'All good.'}
          </p>
        </div>
      )}
    </div>
  );
}
