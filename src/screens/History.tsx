import { api } from '../api';
import { IconClose, IconPlus } from '../components/Icons';
import { useApp } from '../store';

export function History() {
  const { conversations, convId, openConversation } = useApp();
  const remove = async (id: string) => {
    await api.deleteConversation(id);
    if (id === convId) useApp.setState({ convId: null, turns: [] });
    useApp.setState({ conversations: await api.conversations() });
  };
  return (
    <aside className="drawer left scroll" aria-label="Past chats">
      <div className="drawer-head">
        <h2>Chats</h2>
        <button className="close" aria-label="Close" onClick={() => useApp.setState({ panel: null })}><IconClose /></button>
      </div>
      <button className="ghost" style={{ justifyContent: 'center' }} onClick={() => openConversation(null)}><IconPlus />New chat</button>
      <div style={{ display: 'flex', flexDirection: 'column', gap: 2 }}>
        {conversations.map((c) => (
          <div key={c.id} className={`history-item ${c.id === convId ? 'on' : ''}`}>
            <button onClick={() => openConversation(c.id)} title={c.title}>{c.title}</button>
            <button className="x" aria-label={`Delete ${c.title}`} onClick={() => remove(c.id)}><IconClose /></button>
          </div>
        ))}
        {conversations.length === 0 && <p className="muted" style={{ fontSize: 14, padding: '8px 12px' }}>No chats yet.</p>}
      </div>
    </aside>
  );
}
