import { Heart } from '../components/Heart';
import { IconArrow } from '../components/Icons';
import { useApp } from '../store';

export function Welcome() {
  const go = useApp((s) => s.go);
  return (
    <section className="screen center" style={{ gap: 56 }}>
      <div className="rise"><Heart size={200} ripple /></div>
      <div style={{ display: 'flex', flexDirection: 'column', gap: 18, alignItems: 'center' }}>
        <h1 className="hero rise" style={{ animationDelay: '.12s' }}>
          Your own AI.<br /><span>On your computer.</span>
        </h1>
        <p className="lead rise" style={{ animationDelay: '.24s' }}>Private. Free. Works offline.</p>
      </div>
      <div className="rise" style={{ display: 'flex', gap: 12, animationDelay: '.36s' }}>
        <button className="btn" onClick={() => go('scan')}>Get started <IconArrow /></button>
        <button className="ghost" style={{ height: 52 }} onClick={() => { go('pick'); }}>I know what I want</button>
      </div>
    </section>
  );
}
