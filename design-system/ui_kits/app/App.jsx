import React from 'react';
import { Shell } from './Shell.jsx';
import { Dashboard } from './Dashboard.jsx';
import { History } from './History.jsx';
import { Transcripts } from './Transcripts.jsx';
import { Reports } from './Reports.jsx';
import { Settings } from './Settings.jsx';
import { Marketplace } from './Marketplace.jsx';
import { AddEntry, IdlePrompt } from './Modals.jsx';
import { Toast } from '../../components/feedback/Toast.jsx';

export function App() {
  const q = new URLSearchParams(location.search);
  const [view, setView] = React.useState(q.get('view') || 'dashboard');
  const [dark, setDark] = React.useState(q.get('theme') !== 'light');
  const [market, setMarket] = React.useState(true);
  const [thinking, setThinking] = React.useState(false);
  const [paused, setPaused] = React.useState(false);
  const [modal, setModal] = React.useState(q.get('modal'));
  const [toast, setToast] = React.useState(null);
  React.useEffect(() => { document.documentElement.classList.toggle('dark', dark); }, [dark]);
  React.useEffect(() => { if (toast) { const t = setTimeout(() => setToast(null), 3000); return () => clearTimeout(t); } }, [toast]);
  const close = () => setModal(null);
  return (
    <>
      <Shell view={view} onView={setView} market={market} onAdd={() => setModal('add')}
        thinking={thinking} onThinking={() => { setThinking(!thinking); setPaused(false); setToast(`Thinking mode ${thinking ? 'stopped' : 'started'}`); }}
        paused={paused} onPause={() => { setPaused(!paused); setThinking(false); setToast(`Tracking ${paused ? 'resumed' : 'paused'}`); }}>
        {view === 'dashboard' && <Dashboard />}
        {view === 'history' && <History />}
        {view === 'transcripts' && <Transcripts />}
        {view === 'reports' && <Reports />}
        {view === 'settings' && <Settings initialTab={q.get('tab')} dark={dark} onDark={setDark} market={market} onMarket={setMarket} onIdle={() => setModal('idle')} />}
        {view === 'marketplace' && <Marketplace />}
      </Shell>
      {modal === 'add' && <AddEntry onClose={() => { close(); setToast('Manual entry added'); }} />}
      {modal === 'idle' && <IdlePrompt onClose={close} />}
      {toast && <div style={{ position: 'fixed', top: 80, right: 20, zIndex: 99 }}><Toast>{toast}</Toast></div>}
    </>
  );
}
