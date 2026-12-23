import { useEffect, useRef, useState } from 'react';

/** A button that asks for a second tap before doing something that can't be undone. */
export function Sure({ label, sure, onConfirm }: { label: string; sure: string; onConfirm: () => Promise<void> }) {
  const [armed, setArmed] = useState(false);
  const t = useRef<number | undefined>(undefined);
  useEffect(() => () => clearTimeout(t.current), []);
  return (
    <button className={`ghost set-danger ${armed ? 'armed' : ''}`} onClick={async () => {
      if (!armed) {
        setArmed(true);
        t.current = window.setTimeout(() => setArmed(false), 3500);
        return;
      }
      clearTimeout(t.current);
      setArmed(false);
      await onConfirm();
    }}>{armed ? sure : label}</button>
  );
}
