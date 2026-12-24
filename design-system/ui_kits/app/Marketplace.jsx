import React from 'react';
import { Card } from '../../components/core/Card.jsx';
import { Button } from '../../components/core/Button.jsx';
import { Icon } from '../../components/core/Icon.jsx';
import { Tabs } from '../../components/navigation/Tabs.jsx';
import { Input } from '../../components/forms/Input.jsx';
import { Badge } from '../../components/data/Badge.jsx';
import { EmptyState } from '../../components/feedback/EmptyState.jsx';

export function Marketplace() {
  const [tab, setTab] = React.useState('discover');
  return (
    <div>
      <div style={{ padding: '16px 24px 0', background: 'var(--surface-card)' }}>
        <div style={{ display: 'flex', gap: 12, marginBottom: 16 }}>
          <div className="tt-section__tile tt-tone-primary"><Icon name="Package" /></div>
          <div><h1 style={{ fontSize: 'var(--text-2xl)' }}>Marketplace</h1><p style={{ fontSize: 'var(--text-sm)', color: 'var(--text-subtle)' }}>Discover and install plugins for TimeTracker</p></div>
        </div>
        <Tabs value={tab} onChange={setTab} tabs={[{ value: 'discover', label: 'Discover' }, { value: 'installed', label: 'Installed (0)' }]} />
      </div>
      {tab === 'installed' ? <EmptyState visual={<Icon name="Package" size={48} />}>No plugins installed</EmptyState> : (
        <div style={{ padding: 24, display: 'grid', gap: 24 }}>
          <Input placeholder="Search plugins..." />
          <div style={{ display: 'grid', gridTemplateColumns: 'repeat(3, 1fr)', gap: 24 }}>
            {['Pomodoro', 'Goals', 'Billing'].map((n, i) => (
              <Card key={n}>
                <div style={{ display: 'flex', gap: 12, marginBottom: 16 }}>
                  <div className="tt-section__tile tt-tone-primary"><Icon name="Package" size={24} /></div>
                  <div style={{ flex: 1 }}><h3 style={{ fontSize: 'var(--text-lg)' }}>{n}</h3><p style={{ fontSize: 'var(--text-sm)', color: 'var(--text-subtle)' }}>by tmtrckr</p></div>
                  {i === 0 && <span><Badge tone="success">Installed</Badge></span>}
                </div>
                <div style={{ display: 'flex', gap: 8 }}><Button variant="secondary" style={{ flex: 1 }}>View Details</Button>{i > 0 && <Button style={{ flex: 1 }}>Install</Button>}</div>
              </Card>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}
