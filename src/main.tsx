import '@fontsource-variable/geist';
import '@fontsource-variable/geist-mono';
import React from 'react';
import ReactDOM from 'react-dom/client';
import App from './App';
import './styles.css';
import { startTheme } from './theme';

startTheme();

// When LocalHeart isn't in front, every animation stops, so it costs the
// graphics chip nothing while you use other apps.
const calm = () => document.documentElement.classList.toggle('paused', document.hidden || !document.hasFocus());
window.addEventListener('focus', calm);
window.addEventListener('blur', calm);
document.addEventListener('visibilitychange', calm);
calm();

ReactDOM.createRoot(document.getElementById('root')!).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
