import React from 'react';
import { Card } from '../../components/core/Card.jsx';
import { Button } from '../../components/core/Button.jsx';
import { Icon } from '../../components/core/Icon.jsx';
import { Badge } from '../../components/data/Badge.jsx';
import { Segments } from './Transcripts.jsx';
import { ROWS, CATS, SESSIONS } from './data.js';

function Row({ r, sel, onSelect }) {
  const [cat, color, icon] = CATS[r.cat];
  const [hover, setHover] = React.useState(false);
  const [transcript, setTranscript] = React.useState(false);
  return (
    <div onMouseEnter={() => setHover(true)} onMouseLeave={() => setHover(false)}
      style={{ borderRadius: 'var(--radius-xl)', transition: 'border-color var(--duration-fast)', border: `1px solid ${sel ? 'var(--primary-500)' : hover ? 'var(--border-field)' : 'var(--border-card)'}`, background: sel ? 'var(--accent-soft)' : 'var(--surface-card)' }}>
      <button type="button" aria-expanded={sel} onClick={onSelect}
        style={{ display: 'flex', width: '100%', gap: 12, padding: 16, border: 0, background: 'none', color: 'inherit', textAlign: 'left', cursor: 'pointer', borderRadius: 'var(--radius-xl)' }}>
        <span style={{ width: 40, height: 40, flexShrink: 0, borderRadius: 'var(--radius-lg)', background: `${color}20`, display: 'grid', placeItems: 'center', fontSize: 18 }}>{icon}</span>
        <span style={{ display: 'block', flex: 1, minWidth: 0 }}>
          <span style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
            <span style={{ fontWeight: 500 }}>{r.app}</span>
            {r.idle && <Badge tone="warning">Idle</Badge>}
            {r.active && <Badge tone="info"><Icon name="Play" size={12} />Active</Badge>}
            <span title={r.full} style={{ marginLeft: 'auto', fontSize: 'var(--text-lg)', fontWeight: 600, fontVariantNumeric: 'tabular-nums' }}>{r.dur}</span>
          </span>
          {r.title && <span style={{ display: 'block', fontSize: 'var(--text-sm)', color: 'var(--text-muted)', marginTop: 4 }}>{r.title}</span>}
          <span style={{ display: 'flex', gap: 16, marginTop: 8, fontSize: 'var(--text-xs)', color: 'var(--text-muted)', fontVariantNumeric: 'tabular-nums' }}><span>{r.time}</span><Badge color={color}>{cat}</Badge></span>
        </span>
      </button>
      {sel && (
        <div style={{ display: 'flex', flexWrap: 'wrap', gap: 8, margin: '0 16px', padding: '16px 0', borderTop: '1px solid var(--border-card)' }}>
          <Button size="sm"><Icon name={r.manual ? 'Pen' : 'Tag'} size={16} />{r.manual ? 'Edit' : 'Create New Rule'}</Button>
          {r.lines && <Button size="sm" variant="secondary" aria-expanded={transcript} onClick={() => setTranscript(!transcript)}><Icon name="ScrollText" size={16} />Transcript ({r.lines})</Button>}
          <Button size="sm" variant="secondary"><Icon name="Trash2" size={16} />Delete</Button>
          {transcript && <div style={{ flexBasis: '100%', marginTop: 8 }}><Segments lines={SESSIONS[0].lines} /></div>}
        </div>
      )}
    </div>
  );
}

export function History() {
  const [open, setOpen] = React.useState(2);
  return (
    <div style={{ display: 'grid', gap: 12 }}>
      <Card padding="sm"><div style={{ display: 'flex', alignItems: 'center', gap: 16, fontSize: 'var(--text-sm)', fontWeight: 500 }}>
        <Icon name="Funnel" size={16} />Filter:
        <select className="tt-field__control" style={{ width: 110 }}><option>All</option><option>Auto</option><option>Focus</option><option>Manual</option></select>
        <Icon name="Calendar" size={16} />Quick Dates:
        {[['Thu', 24], ['Wed', 23], ['Tue', 22]].map(([d, n], i) => (
          <span key={n} style={{ textAlign: 'center', padding: '4px 8px', borderRadius: 'var(--radius-lg)', border: '1px solid var(--border-field)', background: i ? 'var(--surface-field)' : 'var(--primary-600)', color: i ? 'var(--text-body)' : '#fff', fontSize: 10, lineHeight: 1.25 }}>{d}<b style={{ display: 'block', fontSize: 16 }}>{n}</b>Dec</span>
        ))}
      </div></Card>
      <h3 style={{ fontSize: 'var(--text-base)', borderBottom: '1px solid var(--border-card)', padding: '8px 0' }}><span style={{ fontSize: 'var(--text-xs)', fontWeight: 400, color: 'var(--text-faint)' }}>Thursday • </span>Thu Dec 24 2026</h3>
      {ROWS.map((r) => <Row key={r.id} r={r} sel={open === r.id} onSelect={() => setOpen(open === r.id ? null : r.id)} />)}
    </div>
  );
}
