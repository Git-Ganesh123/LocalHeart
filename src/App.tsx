import { useEffect } from 'react';
import { UpdatePill } from './components/UpdatePill';
import { api } from './api';
import { Heart } from './components/Heart';
import { IconBrains, IconChat, IconHistory, IconLearn, IconShield, IconTeach, IconTune, IconWifi } from './components/Icons';
import { Chat } from './screens/Chat';
import { Download } from './screens/Download';
import { History } from './screens/History';
import { Learn } from './screens/Learn';
import { Teach } from './screens/Teach';
import { Pick } from './screens/Pick';
import { Scan } from './screens/Scan';
import { Tune } from './screens/Tune';
import { Welcome } from './screens/Welcome';
import { useApp } from './store';

export default function App() {
  const { screen, panel, toast, settings, boot, go } = useApp();
  useEffect(() => {
    boot();
  }, [boot]);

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
          <button className={`icon-btn ${screen === 'pick' ? 'on' : ''}`} aria-label="Brains" title="Brains" onClick={() => go('pick')}><IconBrains /></button>
          <button className={`icon-btn ${panel === 'history' ? 'on' : ''}`} aria-label="Past chats" title="Past chats" onClick={() => togglePanel('history')}><IconHistory /></button>
          <button className={`icon-btn ${panel === 'tune' ? 'on' : ''}`} aria-label="Tune" title="Tune" onClick={() => togglePanel('tune')}><IconTune /></button>
          <button className={`icon-btn ${panel === 'teach' ? 'on' : ''}`} aria-label="Teach it about you" title="Teach it about you" onClick={() => togglePanel('teach')}><IconTeach /></button>
          <button className={`icon-btn ${screen === 'learn' ? 'on' : ''}`} aria-label="Understand these models" title="Understand these models" onClick={() => go('learn')}><IconLearn /></button>
          <div className="spacer" />
          <button className={`icon-btn ${settings?.offline ? 'on' : ''}`} aria-pressed={!!settings?.offline}
            aria-label={settings?.offline ? 'Offline mode on' : 'Offline mode off'} title="Offline mode" onClick={toggleOffline}>
            <IconWifi off={settings?.offline} />
          </button>
          <button className={`icon-btn ${settings?.family ? 'safe' : ''}`} aria-label={settings?.family ? 'Family mode on' : 'Family mode'}
            title="Family mode" onClick={() => togglePanel('tune')}><IconShield /></button>
        </nav>
      )}
      <main>
        {screen === 'welcome' && <Welcome />}
        {screen === 'scan' && <Scan />}
        {screen === 'pick' && <Pick />}
        {screen === 'download' && <Download />}
        {screen === 'chat' && <Chat />}
        {screen === 'learn' && <Learn />}
        {panel && <div className="scrim" onClick={() => useApp.setState({ panel: null })} />}
        {panel === 'tune' && <Tune />}
        {panel === 'history' && <History />}
        {panel === 'teach' && <Teach />}
        {toast && <div className="toast" role="status">{toast}</div>}
        {settings && !onboarding && <UpdatePill offline={settings.offline} />}
      </main>
    </div>
  );
}
