import { useEffect, useState } from 'react';
import { api, type Hardware } from '../api';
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
            <p className="muted">Your computer suits {TIER[hw.tier]} AIs.</p>
            <button className="btn" style={{ alignSelf: 'flex-start' }} onClick={() => useApp.getState().go('pick')}>See them</button>
          </div>
        )}
      </div>
    </section>
  );
}
