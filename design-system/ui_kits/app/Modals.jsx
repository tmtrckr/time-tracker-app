import React from 'react';
import { Modal } from '../../components/feedback/Modal.jsx';
import { Button } from '../../components/core/Button.jsx';
import { Input } from '../../components/forms/Input.jsx';
import { Select } from '../../components/forms/Select.jsx';
import { Icon } from '../../components/core/Icon.jsx';

const Pick = ({ items, value, onChange, column }) => (
  <div style={{ display: 'flex', gap: column ? 12 : 8, marginBottom: 20 }}>
    {items.map(([n, c, i]) => (
      <button type="button" key={n} onClick={() => onChange(n)} style={{ flex: column ? 1 : 'none', display: 'flex', flexDirection: column ? 'column' : 'row', alignItems: 'center', gap: column ? 4 : 8, padding: column ? 16 : '8px 16px', cursor: 'pointer', color: 'var(--text-body)', fontSize: 'var(--text-sm)', borderRadius: column ? 'var(--radius-xl)' : 'var(--radius-lg)', border: `2px solid ${value === n ? c : 'var(--border-card)'}`, background: value === n ? `${c}20` : 'transparent' }}>
        <span style={{ fontSize: column ? 24 : 14 }}>{i}</span>{n}
      </button>
    ))}
  </div>
);
const PINNED = [['Communication', '#2196F3', '💬'], ['Meetings', '#9C27B0', '🎥'], ['Break', '#795548', '☕']];

export function AddEntry({ onClose }) {
  const [c, setC] = React.useState('Meetings');
  return (
    <Modal title="Add Entry" onClose={onClose} animation="slide-up">
      <Pick items={PINNED} value={c} onChange={setC} />
      <div style={{ display: 'grid', gap: 20 }}>
        <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 16 }}><Input label="Start Time" type="datetime-local" defaultValue="2026-12-24T10:00" /><Input label="End Time" type="datetime-local" defaultValue="2026-12-24T10:15" /></div>
        <Select label="Category" options={[{ value: '', label: 'Select category...' }]} />
        <Input label="Description (optional)" multiline rows={3} placeholder="What were you working on?" />
        <div style={{ display: 'flex', gap: 12 }}><Button variant="success" style={{ flex: 1 }} onClick={onClose}><Icon name="Check" size={16} />Save</Button><Button variant="secondary" style={{ flex: 1 }} onClick={onClose}><Icon name="X" size={16} />Cancel</Button></div>
      </div>
    </Modal>
  );
}

export function IdlePrompt({ onClose }) {
  const [c, setC] = React.useState(null);
  return (
    <Modal animation="scale-in">
      <div style={{ textAlign: 'center', marginBottom: 24 }}>
        <Icon name="Hand" size={40} style={{ display: 'block', margin: '0 auto 8px', color: 'var(--accent-text)' }} />
        <h2 className="tt-modal__title">You're back!</h2>
        <p style={{ color: 'var(--text-muted)', marginTop: 4 }}>Away for: <b title="0h 12m 4s" style={{ color: 'var(--accent-text)', fontWeight: 500 }}>12m</b></p>
      </div>
      <Pick column items={PINNED} value={c} onChange={setC} />
      {c && <div style={{ marginBottom: 24 }}><Input label="Comment (optional)" placeholder="What were you thinking about, who did you call..." /></div>}
      <div style={{ display: 'flex', gap: 12 }}><Button variant="secondary" style={{ flex: 1 }} onClick={onClose}>Skip</Button><Button style={{ flex: 1 }} disabled={!c} onClick={onClose}>Save</Button></div>
    </Modal>
  );
}
