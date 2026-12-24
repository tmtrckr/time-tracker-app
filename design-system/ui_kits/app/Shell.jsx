import React from 'react';
import { NavItem } from '../../components/navigation/NavItem.jsx';
import { Button } from '../../components/core/Button.jsx';
import { Icon } from '../../components/core/Icon.jsx';

const NAV = [['dashboard', 'Dashboard', 'LayoutDashboard'], ['history', 'History', 'History'], ['transcripts', 'Transcripts', 'ScrollText'], ['reports', 'Reports', 'FileText'], ['marketplace', 'Marketplace', 'Package'], ['settings', 'Settings', 'Settings']];
const bar = { height: 'var(--header-height)', flexShrink: 0, background: 'var(--surface-card)', borderBottom: '1px solid var(--border-card)', display: 'flex', alignItems: 'center' };

export function Shell({ view, onView, market, thinking, onThinking, paused, onPause, onAdd, children }) {
  const state = thinking ? ['Thinking', 'var(--color-thinking)'] : paused ? ['Paused', 'var(--gray-400)'] : ['Tracking', 'var(--green-500)'];
  return (
    <div style={{ display: 'flex', height: '100vh', overflow: 'hidden' }}>
      <aside style={{ width: 'var(--sidebar-width)', flexShrink: 0, background: 'var(--surface-card)', borderRight: '1px solid var(--border-card)', display: 'flex', flexDirection: 'column' }}>
        <div style={{ ...bar, padding: '0 24px', gap: 12 }}>
          <img src="../../assets/favicon.svg" alt="" width="40" height="40" />
          <span style={{ fontSize: 'var(--text-xl)', fontWeight: 700, letterSpacing: 'var(--tracking-tight)' }}>TimeTracker</span>
        </div>
        <div className="kit-today" style={{ margin: '16px 16px 0', padding: 20, borderRadius: 'var(--radius-xl)', boxShadow: 'var(--shadow-sm)' }}>
          <p className="tt-stat__label" style={{ color: 'var(--accent-text)', letterSpacing: 'var(--tracking-wide)', marginBottom: 8 }}>Today</p>
          <p style={{ fontSize: 'var(--text-3xl)', lineHeight: 'var(--leading-3xl)', fontWeight: 700, marginBottom: 12, fontVariantNumeric: 'tabular-nums' }} title="6h 9m 18s">6h 9m</p>
          <div style={{ display: 'flex', alignItems: 'center', gap: 8, fontSize: 'var(--text-xs)', fontWeight: 500, color: 'var(--accent-text)' }}>
            <span style={{ width: 10, height: 10, borderRadius: 99, background: state[1] }} />{state[0]}
          </div>
        </div>
        <nav style={{ padding: 16, display: 'grid', gap: 8 }}>
          {NAV.filter(([id]) => market || id !== 'marketplace').map(([id, label, icon]) => (
            <NavItem key={id} icon={<Icon name={icon} />} label={label} active={view === id} onClick={() => onView(id)} />
          ))}
        </nav>
      </aside>
      <div style={{ flex: 1, minWidth: 0, display: 'flex', flexDirection: 'column' }}>
        <header style={{ ...bar, padding: '0 24px', justifyContent: 'space-between', boxShadow: 'var(--shadow-sm)' }}>
          <button type="button" style={{ display: 'flex', alignItems: 'center', gap: 12, padding: '8px 16px', background: 'var(--surface-sunken)', border: '1px solid var(--border-card)', borderRadius: 'var(--radius-lg)', color: 'inherit', textAlign: 'left' }}>
            <Icon name="Calendar" />
            <span><span style={{ display: 'block', fontSize: 'var(--text-sm)', lineHeight: 'var(--leading-sm)', fontWeight: 500 }}>Today</span><span style={{ display: 'block', fontSize: 'var(--text-xs)', color: 'var(--text-muted)' }}>Thursday, December 24</span></span>
            <Icon name="ChevronDown" size={16} />
          </button>
          <div style={{ display: 'flex', gap: 12 }}>
            <Button variant={thinking ? 'thinking' : 'ghost'} onClick={onThinking}><Icon name="Brain" />Thinking</Button>
            <Button variant={paused ? 'paused' : 'ghost'} onClick={onPause}><Icon name={paused ? 'Play' : 'Pause'} />{paused ? 'Resume' : 'Pause'}</Button>
            <Button variant="ghost"><Icon name="Download" />Export</Button>
            <Button onClick={onAdd}><Icon name="Plus" />Add Entry</Button>
          </div>
        </header>
        <main style={{ flex: 1, overflowY: 'auto', padding: view === 'settings' || view === 'marketplace' ? 0 : 'var(--page-padding)' }}>{children}</main>
      </div>
    </div>
  );
}
