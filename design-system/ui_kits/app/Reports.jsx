import React from 'react';
import { Card } from '../../components/core/Card.jsx';
import { Icon } from '../../components/core/Icon.jsx';
import { Select } from '../../components/forms/Select.jsx';
import { SegmentedControl } from '../../components/forms/SegmentedControl.jsx';

const h3 = { fontSize: 'var(--text-lg)', fontWeight: 600, marginBottom: 16 };
const two = { display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 'var(--grid-gap)' };
const label = { fontSize: 'var(--text-sm)', color: 'var(--text-subtle)', marginBottom: 4 };

export function Reports() {
  const [p, setP] = React.useState('week');
  return (
    <div style={{ display: 'grid', gap: 32 }}>
      <div style={{ display: 'flex', alignItems: 'center', gap: 16 }}>
        <h1 style={{ fontSize: 'var(--text-2xl)', marginRight: 'auto' }}>Reports</h1>
        <SegmentedControl value={p} onChange={setP} options={[{ value: 'today', label: 'Day' }, { value: 'week', label: 'Week' }, { value: 'month', label: 'Month' }]} />
        <button type="button" style={{ display: 'flex', alignItems: 'center', gap: 8, padding: '8px 16px', border: 0, borderRadius: 'var(--radius-lg)', background: 'var(--primary-600)', color: '#fff', cursor: 'pointer' }}><Icon name="Download" size={16} />Export CSV</button>
      </div>
      <Card padding="sm">
        <h3 style={{ display: 'flex', alignItems: 'center', gap: 8, fontSize: 'var(--text-sm)', fontWeight: 600, color: 'var(--text-body)', marginBottom: 12 }}><Icon name="Funnel" size={16} />Filters</h3>
        <div style={{ width: 280 }}><Select label="Domain" options={[{ value: '', label: 'All Domains' }, { value: 'github.com', label: 'github.com' }]} /></div>
      </Card>
      <div style={two}>
        <Card padding="sm"><p style={label}>Total Time</p><p className="tt-stat__value" title="31h 20m 4s">31h 20m</p></Card>
        <Card padding="sm"><p style={label}>Productive</p><p className="tt-stat__value" title="22h 5m 40s" style={{ color: 'var(--green-600)' }}>22h 5m</p></Card>
      </div>
      <div style={two}>
        <Card><h3 style={h3}>Top Apps</h3>
          {[['Code.exe', 100], ['chrome.exe', 68], ['Slack.exe', 41], ['Zoom.exe', 30]].map(([n, v]) => <div key={n} style={{ display: 'flex', alignItems: 'center', gap: 8, marginBottom: 12, fontSize: 'var(--text-xs)', color: 'var(--text-subtle)' }}><span style={{ width: 80, textAlign: 'right' }}>{n}</span><span style={{ flex: 1 }}><i style={{ display: 'block', height: 28, width: `${v}%`, background: 'var(--chart-total)', borderRadius: '0 4px 4px 0' }} /></span></div>)}
          <div style={{ display: 'flex', justifyContent: 'space-between', marginLeft: 88, fontSize: 'var(--text-xs)', color: 'var(--text-subtle)', fontVariantNumeric: 'tabular-nums' }}>{['0h', '2.5h', '5h', '7.5h', '10h'].map((t) => <span key={t}>{t}</span>)}</div>
        </Card>
        <Card><h3 style={h3}>Daily Trend</h3>
          <svg viewBox="0 0 400 200" style={{ width: '100%' }}>
            {[20, 70, 120, 170].map((y) => <line key={y} x1="0" x2="400" y1={y} y2={y} stroke="var(--border-card)" strokeDasharray="3 3" />)}
            <polyline fill="none" strokeWidth="2" stroke="var(--chart-total)" points="10,80 73,60 136,95 199,40 262,70 325,160 390,175" />
            <polyline fill="none" strokeWidth="2" stroke="var(--chart-productive)" points="10,115 73,95 136,120 199,75 262,100 325,180 390,185" />
          </svg>
          <p style={{ textAlign: 'center', fontSize: 'var(--text-sm)' }}><span style={{ color: 'var(--chart-productive)' }}>● Productive</span>&ensp;<span style={{ color: 'var(--chart-total)' }}>● Total</span></p>
        </Card>
      </div>
    </div>
  );
}
