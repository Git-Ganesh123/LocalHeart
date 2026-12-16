import { useId } from 'react';

/** The AI. A glowing heart that beats while idle, races while thinking,
 *  and grows while it downloads. */

const PATH =
  'M50 89C50 89 5 62 5 31C5 15 17 4 31 4C40 4 47 9 50 17C53 9 60 4 69 4C83 4 95 15 95 31C95 62 50 89 50 89Z';

type Mode = 'idle' | 'think' | 'still';

function mix(a: string, b: string, t: number) {
  const p = (h: string) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
  const [x, y] = [p(a), p(b)];
  return '#' + x.map((v, i) => Math.round(v + (y[i] - v) * t).toString(16).padStart(2, '0')).join('');
}

function stops(color: string) {
  if (color.toUpperCase() === '#FF7A3D')
    return ['#FFE9D2', '#FFB36B', '#FF7A3D', '#A3330E', '#2A0D04'];
  return [mix(color, '#FFFFFF', 0.85), mix(color, '#FFFFFF', 0.35), color, mix(color, '#000000', 0.55), mix(color, '#000000', 0.88)];
}

export function Heart({
  size = 120,
  color = '#FF7A3D',
  mode = 'idle',
  ripple = false,
  halo = true,
}: {
  size?: number;
  color?: string;
  mode?: Mode;
  ripple?: boolean;
  halo?: boolean;
}) {
  const id = useId().replace(/:/g, '');
  const s = stops(color);
  const glow = `drop-shadow(0 0 ${Math.max(6, size * 0.28)}px ${color}66)`;
  return (
    <div className={`heart ${mode}`} style={{ width: size, height: size * 0.92 }} aria-hidden="true">
      {ripple && (
        <>
          <svg className="ring" viewBox="0 0 100 92">
            <path d={PATH} fill="none" stroke={s[1]} strokeOpacity="0.5" strokeWidth="0.8" />
          </svg>
          <svg className="ring" viewBox="0 0 100 92">
            <path d={PATH} fill="none" stroke={s[1]} strokeOpacity="0.5" strokeWidth="0.8" />
          </svg>
        </>
      )}
      <svg width={size} height={size * 0.92} viewBox="0 0 100 92" style={{ filter: glow }}>
        <defs>
          <radialGradient id={`g${id}`} cx="36%" cy="30%" r="78%">
            <stop offset="0%" stopColor={s[0]} />
            <stop offset="18%" stopColor={s[1]} />
            <stop offset="46%" stopColor={s[2]} />
            <stop offset="80%" stopColor={s[3]} />
            <stop offset="100%" stopColor={s[4]} />
          </radialGradient>
          <radialGradient id={`s${id}`} cx="70%" cy="85%" r="70%">
            <stop offset="0%" stopColor="#000" stopOpacity="0.45" />
            <stop offset="100%" stopColor="#000" stopOpacity="0" />
          </radialGradient>
        </defs>
        <g className="body">
          <path d={PATH} fill={`url(#g${id})`} />
          <path d={PATH} fill={`url(#s${id})`} />
          {halo && mode !== 'still' && (
            <path
              className="halo"
              d={PATH}
              pathLength={100}
              fill="none"
              stroke={s[1]}
              strokeWidth={size > 60 ? 1.2 : 2}
              strokeLinecap="round"
              strokeDasharray="14 86"
              transform="translate(50 47) scale(1.1) translate(-50 -47)"
              opacity="0.9"
            />
          )}
        </g>
      </svg>
    </div>
  );
}
