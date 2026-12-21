import '@fontsource-variable/geist';
import '@fontsource-variable/geist-mono';
import React from 'react';
import ReactDOM from 'react-dom/client';
import { getCurrentWindow } from '@tauri-apps/api/window';
import App from './App';
import { Quick } from './screens/Quick';
import './styles.css';
import { startTheme } from './theme';

startTheme();

// The Quick Ask pop-up is the same page in its own small, see-through window.
const isQuick = (() => { try { return getCurrentWindow().label === 'quick'; } catch { return false; } })();
document.documentElement.classList.toggle('quick', isQuick);

// When LocalHeart isn't in front, every animation stops, so it costs the
// graphics chip nothing while you use other apps.
const calm = () => document.documentElement.classList.toggle('paused', document.hidden || !document.hasFocus());
window.addEventListener('focus', calm);
window.addEventListener('blur', calm);
document.addEventListener('visibilitychange', calm);
calm();

ReactDOM.createRoot(document.getElementById('root')!).render(
  <React.StrictMode>
    {isQuick ? <Quick /> : <App />}
  </React.StrictMode>,
);
