import React from 'react';
import { Button } from '../../components/core/Button.jsx';
import { Icon } from '../../components/core/Icon.jsx';
import { NavItem } from '../../components/navigation/NavItem.jsx';
import { Toggle } from '../../components/forms/Toggle.jsx';
import { Input } from '../../components/forms/Input.jsx';
import { Select } from '../../components/forms/Select.jsx';
import { Badge } from '../../components/data/Badge.jsx';
import { Card } from '../../components/core/Card.jsx';
import { SettingsCard, Transcription, Agents } from './Transcription.jsx';



const row = { display: 'flex', alignItems: 'center', gap: 16, padding: 16, background: 'var(--surface-row)', borderRadius: 'var(--radius-lg)' };
const Title = ({ title, sub, children }) => (
  <div style={{ display: 'flex', alignItems: 'center', gap: 16 }}>
    <div style={{ marginRight: 'auto' }}><h1 style={{ fontSize: 'var(--text-2xl)' }}>{title}</h1><p style={{ fontSize: 'var(--text-sm)', color: 'var(--text-muted)' }}>{sub}</p></div>{children}
  </div>
);

export function Settings({ dark, onDark, market, onMarket, onIdle, initialTab }) {
  const [tab, setTab] = React.useState(initialTab || 'general');
  const [auto, setAuto] = React.useState(true);
  return (
    <div style={{ display: 'flex', height: '100%' }}>
      <div style={{ width: 'var(--subnav-width)', flexShrink: 0, padding: 16, background: 'var(--surface-card)', borderRight: '1px solid var(--border-card)' }}>
        {[['general', 'General', 'Settings'], ['categories', 'Categories', 'Tag'], ['rules', 'Rules', 'FileText'], ['transcription', 'Transcription', 'Mic'], ['agents', 'Agents', 'Bot'], ['about', 'About', 'Info']].map(([id, label, icon]) => (
          <div key={id} style={{ marginBottom: 8 }}><NavItem variant="sub" icon={<Icon name={icon} />} label={label} active={tab === id} onClick={() => setTab(id)} /></div>
        ))}
      </div>
      <div style={{ flex: 1, overflowY: 'auto', padding: 24, display: 'grid', gap: 24, alignContent: 'start' }}>
        {tab === 'general' && <>
          <SettingsCard title="Application Settings">
            <Toggle checked={auto} onChange={setAuto} label="Autostart with System" description="Launch application on system login" />
            <Toggle checked={dark} onChange={onDark} label="Dark Theme" description="Use dark appearance" />
            <Toggle checked={market} onChange={onMarket} label="Marketplace" description="Show plugin marketplace in navigation" />
          </SettingsCard>
          <SettingsCard title="Tracking Settings">
            <Input label="Idle Threshold (seconds)" type="number" defaultValue={120} help="Time before activity is marked as idle" />
            <Select label="Time Format" options={[{ value: '24h', label: '24-hour' }, { value: '12h', label: '12-hour' }]} />
          </SettingsCard>
          <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8 }}><Button variant="ghost" onClick={onIdle}>Preview idle prompt</Button><Button>Save Settings</Button></div>
        </>}
        {tab === 'categories' && <>
          <Title title="Categories" sub="Organize and manage your activity categories"><Button size="sm">+ New Category</Button></Title>
          <Card><div style={{ display: 'grid', gap: 12 }}>
            {[['Work', '#4CAF50', '💼', '✓ Productive'], ['Communication', '#2196F3', '💬', '✓ Productive'], ['Browser', '#FF9800', '🌐', '— Neutral']].map(([n, c, i, s]) => (
              <div key={n} style={row}>
                <div style={{ width: 40, height: 40, borderRadius: 8, background: `${c}20`, display: 'grid', placeItems: 'center' }}>{i}</div>
                <div style={{ flex: 1 }}><h4 style={{ fontWeight: 500 }}>{n}</h4><p style={{ fontSize: 'var(--text-sm)', color: 'var(--text-muted)' }}>{s}</p></div>
                <span style={{ width: 24, height: 24, borderRadius: 99, background: c, border: '2px solid #fff', boxShadow: 'var(--shadow-md)' }} />
                <Button size="sm" variant="secondary"><Icon name="Pen" size={16} /></Button>
              </div>
            ))}
          </div></Card>
        </>}
        {tab === 'rules' && <>
          <Title title="Rules" sub="Configure automatic categorization rules for your activities"><Button size="sm" variant="secondary"><Icon name="RotateCcw" size={16} />Apply to Existing</Button><Button size="sm">+ New Rule</Button></Title>
          <Card><div style={{ display: 'grid', gap: 12 }}>
            {[['Application', 'Code', '💼 Work', 10, 'Smartphone'], ['Window Title', '*YouTube*', '🎮 Entertainment', 15, 'AppWindow']].map(([t, p, c, pr, icon]) => (
              <div key={p} style={row}>
                <div style={{ flex: 1 }}><Badge tone="info"><Icon name={icon} size={12} />{t}</Badge> <code style={{ fontSize: 'var(--text-sm)', fontFamily: 'var(--font-mono)' }}>{p}</code><p style={{ fontSize: 'var(--text-sm)', color: 'var(--text-muted)', marginTop: 4 }}>→ {c}</p></div>
                <span style={{ fontSize: 'var(--text-sm)', color: 'var(--text-subtle)' }}>Priority: {pr}</span>
                <Button size="sm" variant="secondary"><Icon name="Pen" size={16} /></Button>
              </div>
            ))}
          </div></Card>
        </>}
        {tab === 'transcription' && <Transcription />}
        {tab === 'agents' && <Agents />}
        {tab === 'about' && <Card><div style={{ textAlign: 'center' }}>
          <img src="../../assets/favicon.svg" alt="" width="80" height="80" style={{ marginBottom: 16 }} /><h2 style={{ fontSize: 'var(--text-2xl)' }}>Time Tracker</h2>
          <p style={{ color: 'var(--text-muted)', margin: '8px 0 16px' }}>Version 0.5.0</p>
          <p>Desktop application for automatic time tracking with smart idle time handling.</p>
          <div style={{ display: 'flex', gap: 8, justifyContent: 'center', marginTop: 24 }}>{['Tauri', 'React', 'TypeScript', 'Rust', 'SQLite', 'Tailwind CSS'].map((t) => <Badge key={t} pill>{t}</Badge>)}</div>
        </div></Card>}
      </div>
    </div>
  );
}
