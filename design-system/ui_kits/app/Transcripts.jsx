import React from 'react';
import { Card } from '../../components/core/Card.jsx';
import { Button } from '../../components/core/Button.jsx';
import { Icon } from '../../components/core/Icon.jsx';
import { Badge } from '../../components/data/Badge.jsx';
import { Modal } from '../../components/feedback/Modal.jsx';
import { EmptyState } from '../../components/feedback/EmptyState.jsx';
import { SESSIONS } from './data.js';

export function Segments({ lines }) {
  return (
    <ul style={{ display: 'grid', gap: 12 }}>
      {lines.map(([time, source, text]) => (
        <li key={time} style={{ display: 'flex', alignItems: 'flex-start', gap: 12, fontSize: 'var(--text-sm)', lineHeight: 'var(--leading-sm)' }}>
          <span style={{ width: 64, flexShrink: 0, fontSize: 'var(--text-xs)', color: 'var(--text-muted)', fontVariantNumeric: 'tabular-nums' }}>{time}</span>
          <span style={{ width: 48, flexShrink: 0 }}><Badge tone={source === 'me' ? 'info' : 'neutral'}>{source}</Badge></span>
          <span style={{ flex: 1, minWidth: 0 }}>{text}</span>
        </li>
      ))}
    </ul>
  );
}

export function Confirm({ title, label, variant = 'danger', cancel = 'Cancel', onClose, onConfirm = onClose, children }) {
  return (
    <Modal title={title} onClose={onClose}>
      <div style={{ display: 'grid', gap: 12, fontSize: 'var(--text-sm)', color: 'var(--text-body)' }}>{children}</div>
      <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 12, marginTop: 24 }}>
        <Button variant="secondary" onClick={onClose}>{cancel}</Button>
        <Button variant={variant} onClick={onConfirm}>{label}</Button>
      </div>
    </Modal>
  );
}

const TODAY = '2026-12-24';

export function Transcripts() {
  const [date, setDate] = React.useState(TODAY);
  const [ask, setAsk] = React.useState(null);
  return (
    <div style={{ display: 'grid', gap: 24 }}>
      <div style={{ display: 'flex', alignItems: 'flex-end', justifyContent: 'space-between', gap: 16, flexWrap: 'wrap' }}>
        <div>
          <h2 style={{ fontSize: 'var(--text-2xl)', lineHeight: 'var(--leading-2xl)' }}>Transcripts</h2>
          <p style={{ fontSize: 'var(--text-sm)', color: 'var(--text-muted)', marginTop: 4 }}>What was said, by you ("me") and by others ("them")</p>
        </div>
        <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
          <input type="date" aria-label="Day" value={date} onChange={(e) => setDate(e.target.value)} className="tt-field__control" style={{ width: 'auto', padding: '6px 12px', fontSize: 'var(--text-sm)' }} />
          <Button variant="secondary" size="sm" onClick={() => setAsk('all')}>Delete All</Button>
        </div>
      </div>
      {date !== TODAY ? <EmptyState icon="ScrollText">No transcripts for this day</EmptyState> : (
        <div style={{ display: 'grid', gap: 16 }}>
          {SESSIONS.map(({ range, lines }) => (
            <Card key={range}>
              <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 12, marginBottom: 16 }}>
                <h3 style={{ fontSize: 'var(--text-base)', fontWeight: 600, fontVariantNumeric: 'tabular-nums' }}>{range}</h3>
                <Button variant="secondary" size="sm" onClick={() => setAsk('one')}><Icon name="Trash2" size={16} />Delete</Button>
              </div>
              <Segments lines={lines} />
            </Card>
          ))}
        </div>
      )}
      {ask === 'one' && <Confirm title="Delete This Session?" label="Delete" onClose={() => setAsk(null)}><p>The whole session is deleted, including any lines from another day. This cannot be undone.</p></Confirm>}
      {ask === 'all' && <Confirm title="Delete All Transcripts?" label="Delete All" onClose={() => setAsk(null)}><p>Every transcript of every day is deleted. This cannot be undone.</p></Confirm>}
    </div>
  );
}
