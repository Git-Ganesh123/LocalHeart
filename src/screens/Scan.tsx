import { useEffect, useState } from 'react';
import { openUrl } from '@tauri-apps/plugin-opener';
import { api, gb, type Hardware } from '../api';
import { Heart } from '../components/Heart';
import { IconTick } from '../components/Icons';
import { useApp } from '../store';

const TIER: Record<Hardware['tier'], string> = {
  starter: 'small',
  everyday: 'everyday',
  power: 'powerful',
  workstation: 'very big',
};

export function Scan() {
  const [hw, setHw] = useState<Hardware | null>(null);
  const [shown, setShown] = useState(0);
  const offers = useApp((s) => s.offers);

  useEffect(() => {
    const started = Date.now();
    api.hardware().then(async (h) => {
      // Let the heart do its thing for a moment.
      await new Promise((r) => setTimeout(r, Math.max(0, 600 - (Date.now() - started))));
      setHw(h);
      useApp.setState({ hardware: h });
      useApp.getState().refresh();
    });
  }, []);

  useEffect(() => {
    if (!hw || shown >= 4) return;
    const t = setTimeout(() => setShown(shown + 1), 550);
    return () => clearTimeout(t);
  }, [hw, shown]);

  const fits = offers.filter((o) => o.fit !== 'big').length;
  const rec = offers.find((o) => o.recommended);
  const rows = hw
    ? [
        { value: `${Math.round(hw.ramGb)} GB`, label: 'Memory' },
        { value: hw.gpuName ?? 'Processor only', label: hw.vramGb ? `Graphics chip · ${Math.round(hw.vramGb)} GB` : 'Graphics chip' },
        { value: `${Math.round(hw.diskFreeGb)} GB free`, label: 'Space' },
      ]
    : [];

  return (
    <section className="scan">
      <Heart size={190} mode={shown >= 4 ? 'idle' : 'think'} ripple />
      <div className="scan-list">
        <p className="label rise" style={{ marginBottom: 8 }}>Checking your computer</p>
        {rows.slice(0, shown).map((r) => (
          <div className="fact rise" key={r.label}>
            <div className="tick"><IconTick /></div>
            <div><b>{r.value}</b><small>{r.label}</small></div>
          </div>
        ))}
        {hw && shown >= 4 && (
          <div className="rise" style={{ display: 'flex', flexDirection: 'column', gap: 20, marginTop: 20 }}>
            <h2 style={{ fontSize: 30 }}>{fits > 0 ? `Great news. ${fits} AIs fit.` : 'Small but mighty.'}</h2>
            <p className="muted">
              {fits === 0
                ? 'Not enough free memory right now. Close a few apps, then check again.'
                : hw.budgetGb < 2.5
                  ? `Small AIs suit this computer. Good for quick answers and short notes.${rec ? ` We picked ${rec.name}.` : ''}`
                  : `Your computer suits ${TIER[hw.tier]} AIs.${rec ? ` We picked ${rec.name}: ${rec.tagline.toLowerCase()}.` : ''}`}
            </p>
            <div style={{ display: 'flex', flexWrap: 'wrap', gap: 10, alignItems: 'center' }}>
              {rec ? (
                <button className="btn" onClick={() => useApp.getState().getModel(rec, true)}>Get {rec.name} · {gb(rec.pick.size)} GB</button>
              ) : null}
              {fits === 0 ? (
                <button className="btn" onClick={async () => {
                  const h = await api.hardware();
                  setHw(h);
                  useApp.setState({ hardware: h });
                  useApp.getState().refresh();
                }}>Check again</button>
              ) : null}
              <button className={rec || fits === 0 ? 'ghost' : 'btn'} style={{ height: 52 }} onClick={() => useApp.getState().go('pick')}>{rec ? 'See all' : 'See them'}</button>
            </div>
            {rec?.restrictive && (
              <p className="muted" style={{ fontSize: 12 }}>
                Getting it means you accept the {rec.license}. <a href="#" onClick={(e) => { e.preventDefault(); openUrl(rec.licenseUrl); }}>Read it</a>
              </p>
            )}
          </div>
        )}
      </div>
    </section>
  );
}
