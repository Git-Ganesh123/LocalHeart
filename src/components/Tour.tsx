import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { IconArrow } from './Icons';
import { useApp } from '../store';

/** `at` matches a data-tour name on the thing being pointed at. */
type Step = { at: string; title: string; line: string; noFamily?: boolean };

const ALL: Step[] = [
  { at: 'ask', title: 'Ask anything', line: 'Type here, or tap the microphone to talk.' },
  { at: 'brains', title: 'Swap brains', line: 'Add a new one, or change which one you chat with.' },
  { at: 'tune', title: 'Make it yours', line: 'Change its personality, imagination and memory.' },
  { at: 'web', title: 'Search the web', line: 'Let it look things up. You choose when it’s on.', noFamily: true },
  { at: 'learn', title: 'See how it thinks', line: 'Curious? A few short slides explain it all.' },
];

const GAP = 20;
const EDGE = 16;
const PAD = 6;

type Spot = { left: number; top: number; width: number; height: number };

/** A short look around the chat, once, for people who just set LocalHeart up. */
export function Tour() {
  const family = useApp((s) => s.settings?.family);
  const end = useApp((s) => s.endTour);
  const steps = ALL.filter((s) => !family || !s.noFamily);
  const [i, setI] = useState(0);
  const [spot, setSpot] = useState<Spot | null>(null);
  const [place, setPlace] = useState<{ left: number; top: number } | null>(null);
  const card = useRef<HTMLDivElement>(null);
  const next = useRef<HTMLButtonElement>(null);
  const step = steps[Math.min(i, steps.length - 1)];
  const last = i >= steps.length - 1;

  // Keep the light on the button, and the card beside it, at any window size.
  useLayoutEffect(() => {
    const put = () => {
      const el = document.querySelector(`[data-tour="${step.at}"]`);
      const c = card.current;
      if (!el || !c) return;
      const r = el.getBoundingClientRect();
      const [w, h] = [c.offsetWidth, c.offsetHeight];
      const wide = r.width > 200; // the message box: the card goes above it
      const left = wide ? r.left + r.width / 2 - w / 2 : r.right + GAP;
      const top = wide ? r.top - h - GAP : r.top + r.height / 2 - h / 2;
      setSpot({ left: r.left - PAD, top: r.top - PAD, width: r.width + PAD * 2, height: r.height + PAD * 2 });
      setPlace({
        left: Math.max(EDGE, Math.min(left, innerWidth - w - EDGE)),
        top: Math.max(EDGE, Math.min(top, innerHeight - h - EDGE)),
      });
    };
    put();
    window.addEventListener('resize', put);
    return () => window.removeEventListener('resize', put);
  }, [step.at]);

  // Once the card has its place: a hidden button can't be focused.
  const placed = !!place;
  useEffect(() => { if (placed) next.current?.focus({ preventScroll: true }); }, [i, placed]);

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key === 'Escape') end();
      else if (e.key === 'ArrowRight') setI((n) => Math.min(n + 1, steps.length - 1));
      else if (e.key === 'ArrowLeft') setI((n) => Math.max(n - 1, 0));
      else if (e.key === 'Tab') {
        // Stay inside the card: everything behind it is covered.
        const all = [...card.current!.querySelectorAll('button')];
        const at = all.indexOf(document.activeElement as HTMLButtonElement);
        all[(at + (e.shiftKey ? -1 : 1) + all.length) % all.length].focus();
      } else return;
      e.preventDefault();
    };
    window.addEventListener('keydown', key);
    return () => window.removeEventListener('keydown', key);
  }, [end, steps.length]);

  return (
    <div className="tour" role="dialog" aria-modal="true" aria-labelledby="tour-title" aria-describedby="tour-line">
      {spot && <div className="tour-spot" style={spot} />}
      <div className="tour-card" ref={card} style={place ?? { visibility: 'hidden' }}>
        <div key={i} className="tour-copy" aria-live="polite">
          <h3 id="tour-title">{step.title}</h3>
          <p id="tour-line">{step.line}</p>
        </div>
        <footer>
          <span className="mono tour-count" aria-label={`Step ${i + 1} of ${steps.length}`}>{i + 1} / {steps.length}</span>
          <button className="link" onClick={end}>Skip</button>
          <button className="btn" ref={next} onClick={() => (last ? end() : setI(i + 1))}>
            {last ? 'Start chatting' : <>Next <IconArrow /></>}
          </button>
        </footer>
      </div>
    </div>
  );
}
