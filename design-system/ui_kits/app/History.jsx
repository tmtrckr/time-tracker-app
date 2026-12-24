import React from 'react';
import { Card } from '../../components/core/Card.jsx';
import { Button } from '../../components/core/Button.jsx';
import { Icon } from '../../components/core/Icon.jsx';
import { Badge } from '../../components/data/Badge.jsx';
import { ROWS, CATS } from './data.js';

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
      {ROWS.map((r) => {
        const [cat, color, icon] = CATS[r.cat];
        const sel = open === r.id;
        return (
          <div key={r.id} onClick={() => setOpen(sel ? null : r.id)} style={{ padding: 16, cursor: 'pointer', borderRadius: 'var(--radius-lg)', border: `1px solid ${sel ? 'var(--primary-500)' : 'var(--border-card)'}`, background: sel ? 'var(--accent-soft)' : 'transparent' }}>
            <div style={{ display: 'flex', gap: 12 }}>
              <div style={{ width: 40, height: 40, borderRadius: 'var(--radius-lg)', background: `${color}20`, display: 'grid', placeItems: 'center', fontSize: 18 }}>{icon}</div>
              <div style={{ flex: 1, minWidth: 0 }}>
                <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                  <h4 style={{ fontWeight: 500 }}>{r.app}</h4>
                  {r.idle && <Badge tone="warning">Idle</Badge>}
                  {r.active && <Badge tone="info"><Icon name="Play" size={12} />Active</Badge>}
                  <b style={{ marginLeft: 'auto', fontSize: 'var(--text-lg)', fontWeight: 600 }}>{r.dur}</b>
                </div>
                {r.title && <p style={{ fontSize: 'var(--text-sm)', color: 'var(--text-muted)', marginTop: 4 }}>{r.title}</p>}
                <div style={{ display: 'flex', gap: 16, marginTop: 8, fontSize: 'var(--text-xs)', color: 'var(--text-muted)' }}><span>{r.time}</span><Badge color={color}>{cat}</Badge></div>
              </div>
            </div>
            {sel && <div style={{ display: 'flex', gap: 8, marginTop: 16, paddingTop: 16, borderTop: '1px solid var(--border-card)' }}>
              <Button size="sm"><Icon name={r.manual ? 'Pen' : 'Tag'} size={16} />{r.manual ? 'Edit' : 'Create New Rule'}</Button>
              <Button size="sm" variant="secondary"><Icon name="Trash2" size={16} />Delete</Button>
            </div>}
          </div>
        );
      })}
    </div>
  );
}
