import type { ReactNode } from 'react';

const Svg = ({ children, size = 20, sw = 1.7 }: { children: ReactNode; size?: number; sw?: number }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={sw}
    strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">{children}</svg>
);

export const IconChat = () => <Svg><path d="M21 12a8 8 0 0 1-11.6 7.1L4 20l1-4.6A8 8 0 1 1 21 12z" /></Svg>;
export const IconBrains = () => (
  <Svg><circle cx="12" cy="12" r="3" /><circle cx="5" cy="6" r="2" /><circle cx="19" cy="6" r="2" /><circle cx="5" cy="18" r="2" /><circle cx="19" cy="18" r="2" /><path d="M6.6 7.2 9.6 10M17.4 7.2 14.4 10M6.6 16.8 9.6 14M17.4 16.8 14.4 14" /></Svg>
);
export const IconTune = () => <Svg><path d="M4 7h10M18 7h2M4 17h4M12 17h8" /><circle cx="16" cy="7" r="2" /><circle cx="10" cy="17" r="2" /></Svg>;
export const IconLearn = () => <Svg><path d="M3 9.5 12 5l9 4.5-9 4.5-9-4.5z" /><path d="M7 11.5V16c1.5 1.4 3.2 2 5 2s3.5-.6 5-2v-4.5M21 9.5V15" /></Svg>;
export const IconTeach = () => <Svg><circle cx="12" cy="8" r="3.5" /><path d="M5 20c.8-3.6 3.6-5.5 7-5.5s6.2 1.9 7 5.5" /><path d="M19 3.5v3M17.5 5h3" /></Svg>;
export const IconHistory = () => <Svg><path d="M3 12a9 9 0 1 0 3-6.7L3 8" /><path d="M3 3v5h5M12 7v5l3 2" /></Svg>;
export const IconShield = () => <Svg><path d="M12 3 5 6v6c0 4.2 3 7.6 7 9 4-1.4 7-4.8 7-9V6l-7-3z" /><path d="m9 12 2 2 4-4" /></Svg>;
export const IconWifi = ({ off }: { off?: boolean }) => (
  <Svg>
    <path d="M5 12.5a10 10 0 0 1 14 0M8.5 16a5 5 0 0 1 7 0M2 9a15 15 0 0 1 20 0" />
    <circle cx="12" cy="19.5" r="0.6" fill="currentColor" />
    {off && <path d="M3 3l18 18" />}
  </Svg>
);
export const IconMic = () => <Svg><rect x="9" y="3" width="6" height="11" rx="3" /><path d="M5.5 11.5a6.5 6.5 0 0 0 13 0M12 18v3" /></Svg>;
export const IconGlobe = () => <Svg size={20} sw={1.8}><circle cx="12" cy="12" r="9" /><path d="M3 12h18M12 3c2.6 2.6 3.9 5.6 3.9 9s-1.3 6.4-3.9 9c-2.6-2.6-3.9-5.6-3.9-9S9.4 5.6 12 3z" /></Svg>;
export const IconArrow = () => <Svg size={18} sw={2}><path d="M5 12h14M13 6l6 6-6 6" /></Svg>;
export const IconBack = () => <Svg size={18} sw={2}><path d="M19 12H5M11 6l-6 6 6 6" /></Svg>;
export const IconUp = () => <Svg size={18} sw={2.2}><path d="M12 19V5M6 11l6-6 6 6" /></Svg>;
export const IconStop = () => <svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true"><rect width="14" height="14" rx="3" fill="var(--on-ember)" /></svg>;
export const IconDown = () => <Svg size={18} sw={2}><path d="M12 4v12M6 10l6 6 6-6M5 20h14" /></Svg>;
export const IconSearch = () => <Svg size={18} sw={1.8}><circle cx="11" cy="11" r="7" /><path d="m20 20-3.5-3.5" /></Svg>;
export const IconClose = () => <Svg size={16} sw={2}><path d="M6 6l12 12M18 6 6 18" /></Svg>;
export const IconLock = () => <Svg size={14} sw={2}><rect x="5" y="11" width="14" height="9" rx="2" /><path d="M8 11V8a4 4 0 0 1 8 0v3" /></Svg>;
export const IconTick = () => <Svg size={18} sw={2.2}><path d="m5 12 5 5 9-10" /></Svg>;
export const IconPlus = () => <Svg size={18} sw={2}><path d="M12 5v14M5 12h14" /></Svg>;
export const IconChevron = () => <Svg size={14} sw={2}><path d="m6 9 6 6 6-6" /></Svg>;
export const IconGear = () => (
  <Svg><circle cx="12" cy="12" r="3" /><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z" /></Svg>
);
