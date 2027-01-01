import { useEffect } from 'react';
import { UpdatePill } from './components/UpdatePill';
import { api } from './api';
import { Heart } from './components/Heart';
import { IconBrains, IconChat, IconGear, IconGlobe, IconHistory, IconLearn, IconShield, IconTeach, IconTune, IconWifi } from './components/Icons';
import { ImportSheet } from './components/Share';
import { OwnSheet } from './components/Own';
import { Tour } from './components/Tour';
import { WebSheet, useWeb } from './components/Web';
import { run, shortcut } from './actions';
import { Chat } from './screens/Chat';
import { Download } from './screens/Download';
import { History } from './screens/History';
import { Learn } from './screens/Learn';
import { Teach } from './screens/Teach';
import { Pick } from './screens/Pick';
import { Scan } from './screens/Scan';
import { Settings } from './screens/Settings';
import { Tune } from './screens/Tune';
import { Welcome } from './screens/Welcome';
import { useApp } from './store';

export default function App() {
  const { screen, panel, toast, settings, sheet, ownPath, tour, models, activeId, boot, go, openSettings } = useApp();
  useEffect(() => {
    boot();
  }, [boot]);
  // The menu bar and the keyboard shortcuts run the same actions.
  useEffect(() => {
    const off = api.onMenu(run);
    const keys = (e: KeyboardEvent) => {
      const a = shortcut(e);
      if (a) { e.preventDefault(); run(a); }
    };
    window.addEventListener('keydown', keys);
    // A model file dropped anywhere on the window.
    const drop = api.onDrop((paths) => {
      const ownPath = paths.find((p) => /\.gguf$/i.test(p));
      if (ownPath && !['welcome', 'scan'].includes(useApp.getState().screen)) useApp.setState({ sheet: 'own', ownPath, panel: null });
    });
    return () => { off.then((f) => f()); drop.then((f) => f()); window.removeEventListener('keydown', keys); };
  }, []);

  const web = useWeb();
  const own = settings?.web.own;
  // Once as the app opens, and again when the switch or the key changes.
  useEffect(() => { useApp.getState().checkLeft(); }, [web, own]);

  const touring = tour && screen === 'chat' && !panel && !sheet && models.some((m) => m.id === activeId);
  const onboarding = screen === 'welcome' || screen === 'scan';
  const togglePanel = (p: 'tune' | 'history' | 'teach') => useApp.setState({ panel: panel === p ? null : p });
  const toggleOffline = async () => {
    if (!settings) return;
    await api.setOffline(!settings.offline);
    useApp.setState({ settings: { ...settings, offline: !settings.offline } });
    useApp.getState().say(settings.offline ? 'Back online. Search and downloads are on.' : 'Offline. Nothing leaves this computer.');
  };

  return (
    <div className="app">
      {!onboarding && (
        <nav className="rail" aria-label="Main">
          <div className="logo"><Heart size={30} mode="still" /></div>
          <button className={`icon-btn ${screen === 'chat' && !panel ? 'on' : ''}`} aria-label="Chat" title="Chat" onClick={() => go('chat')}><IconChat /></button>
          <button className={`icon-btn ${screen === 'pick' ? 'on' : ''}`} data-tour="brains" aria-label="Brains" title="Brains" onClick={() => go('pick')}><IconBrains /></button>
          <button className={`icon-btn ${panel === 'history' ? 'on' : ''}`} aria-label="Past chats" title="Past chats" onClick={() => togglePanel('history')}><IconHistory /></button>
          <button className={`icon-btn ${panel === 'tune' ? 'on' : ''}`} data-tour="tune" aria-label="Tune" title="Tune" onClick={() => togglePanel('tune')}><IconTune /></button>
          <button className={`icon-btn ${panel === 'teach' ? 'on' : ''}`} aria-label="Teach it about you" title="Teach it about you" onClick={() => togglePanel('teach')}><IconTeach /></button>
          {!settings?.family && (
            <button className={`icon-btn ${web || sheet === 'web' ? 'on' : ''}`} data-tour="web" aria-label={`Search the web, ${web ? 'on' : 'off'}`}
              title="Search the web" onClick={() => useApp.setState({ sheet: 'web' })}><IconGlobe /></button>
          )}
          <button className={`icon-btn ${screen === 'learn' ? 'on' : ''}`} data-tour="learn" aria-label="Understand these models" title="Understand these models" onClick={() => go('learn')}><IconLearn /></button>
          <div className="spacer" />
          <button className={`icon-btn ${settings?.offline ? 'on' : ''}`} aria-pressed={!!settings?.offline}
            aria-label={settings?.offline ? 'Offline mode on' : 'Offline mode off'} title="Offline mode" onClick={toggleOffline}>
            <IconWifi off={settings?.offline} />
          </button>
          {settings?.family && (
            <button className="icon-btn safe" aria-label="Family mode on" title="Family mode is on" onClick={() => openSettings()}><IconShield /></button>
          )}
          <button className={`icon-btn ${screen === 'settings' ? 'on' : ''}`} aria-label="Settings" title="Settings" onClick={() => openSettings()}><IconGear /></button>
        </nav>
      )}
      <main>
        {screen === 'welcome' && <Welcome />}
        {screen === 'scan' && <Scan />}
        {screen === 'pick' && <Pick />}
        {screen === 'download' && <Download />}
        {screen === 'chat' && <Chat />}
        {screen === 'learn' && <Learn />}
        {screen === 'settings' && <Settings />}
        {panel && <div className="scrim" onClick={() => useApp.setState({ panel: null })} />}
        {panel === 'tune' && <Tune />}
        {panel === 'history' && <History />}
        {panel === 'teach' && <Teach />}
        {sheet === 'import' && <ImportSheet onClose={() => useApp.setState({ sheet: null })} />}
        {sheet === 'own' && <OwnSheet start={ownPath} />}
        {sheet === 'web' && <WebSheet />}
        {toast && <div className="toast" role="status">{toast}</div>}
        {settings && !onboarding && <UpdatePill offline={settings.offline} version={settings.version} />}
      </main>
      {touring && <Tour />}
    </div>
  );
}
