import { useEffect, useState } from 'react';
import { openUrl } from '@tauri-apps/plugin-opener';
import { api } from './api';
import { Heart } from './components/Heart';
import { IconBrains, IconChat, IconHistory, IconShield, IconTune, IconUp, IconWifi } from './components/Icons';
import { Chat } from './screens/Chat';
import { Download } from './screens/Download';
import { History } from './screens/History';
import { Pick } from './screens/Pick';
import { Scan } from './screens/Scan';
import { Tune } from './screens/Tune';
import { Welcome } from './screens/Welcome';
import { useApp } from './store';

export default function App() {
  const { screen, panel, toast, settings, boot, go } = useApp();
  const [update, setUpdate] = useState<string | null>(null);
  useEffect(() => {
    boot();
  }, [boot]);
  useEffect(() => {
    if (settings && !settings.offline) api.checkUpdate().then(setUpdate).catch(() => {});
  }, [settings?.offline]);

  const onboarding = screen === 'welcome' || screen === 'scan';
  const togglePanel = (p: 'tune' | 'history') => useApp.setState({ panel: panel === p ? null : p });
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
          <div className="spacer" />
          {update && (
            <button className="icon-btn update" aria-label={`New version ${update}`} title={`New version ${update}`}
              onClick={() => openUrl('https://git-ganesh123.github.io/LocalHeart/')}><IconUp /><i /></button>
          )}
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
        {panel && <div className="scrim" onClick={() => useApp.setState({ panel: null })} />}
        {panel === 'tune' && <Tune />}
        {panel === 'history' && <History />}
        {toast && <div className="toast" role="status">{toast}</div>}
      </main>
    </div>
  );
}
