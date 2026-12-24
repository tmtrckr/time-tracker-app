import React from 'react';
import { Card } from '../../components/core/Card.jsx';
import { SectionHeader } from '../../components/core/SectionHeader.jsx';
import { StatTile } from '../../components/data/StatTile.jsx';
import { ProgressRow } from '../../components/data/ProgressRow.jsx';
import { Badge } from '../../components/data/Badge.jsx';
import { Callout } from '../../components/feedback/Callout.jsx';
import { APPS, CATS } from './data.js';

const two = { display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 'var(--grid-gap)' };
const SLICES = [['work', 0, 34], ['web', 34, 56], ['comm', 56, 70], ['meet', 70, 82], ['un', 82, 100]];
const BLOCKS = [['meet', 8, 3], ['work', 13, 18], ['comm', 32, 7], ['web', 41, 10], ['un', 52, 5, true], ['work', 60, 25]];

export function Dashboard() {
  return (
    <div style={{ display: 'grid', gap: 32 }}>
      <div style={{ display: 'grid', gridTemplateColumns: '1fr 2fr', gap: 'var(--grid-gap)' }}>
        <Card><div style={{ display: 'grid', gap: 16 }}>
          <StatTile icon="Clock" label="Total Time" value="6h 9m" title="6h 9m 8s" />
          <StatTile icon="TrendingUp" tone="green" label="Productive" value="3h 57m" title="3h 57m 51s" />
          <StatTile icon="Target" tone="yellow" label="Productivity" value="64%" />
        </div></Card>
        <Card padding="sm">
          <SectionHeader icon="Lightbulb" title="Insights" />
          <div style={{ display: 'grid', gap: 8 }}>
            <Callout title="Uncategorized Activities">You have 10 uncategorized apps. Categorize them to get better insights.</Callout>
            <Callout title="Most Used App" icon="TrendingUp">Code.exe accounts for 34% of your tracked time.</Callout>
          </div>
        </Card>
      </div>
      <div style={two}>
        <Card>
          <SectionHeader icon="ChartColumn" title="By Category" />
          <div style={{ width: 180, height: 180, margin: '0 auto 24px', borderRadius: '50%', background: `conic-gradient(${SLICES.map(([c, a, b]) => `${CATS[c][1]} ${a}% ${b}%`).join(',')})`, mask: 'radial-gradient(circle, transparent 59px, #000 60px)' }} />
          <div style={{ display: 'flex', flexWrap: 'wrap', gap: 12, justifyContent: 'center' }}>
            {SLICES.map(([c]) => <span key={c} style={{ display: 'flex', alignItems: 'center', gap: 8, fontSize: 'var(--text-sm)', fontWeight: 500, padding: '6px 12px', borderRadius: 'var(--radius-lg)', background: 'var(--surface-row)' }}><i style={{ width: 12, height: 12, borderRadius: 99, background: CATS[c][1] }} />{CATS[c][2]} {CATS[c][0]}</span>)}
          </div>
        </Card>
        <Card>
          <SectionHeader icon="ChartColumn" title="Top Applications" tone="blue" />
          <div style={{ display: 'grid', gap: 20 }}>
            {APPS.map(([name, c, value, title, percent, fill], i) => <ProgressRow key={name} rank={i + 1} name={name} badge={<Badge pill color={CATS[c][1]}>{CATS[c][2]} {CATS[c][0]}</Badge>} value={value} title={title} percent={percent} fill={fill} color={CATS[c][1]} />)}
          </div>
        </Card>
      </div>
      <Card>
        <SectionHeader icon="Clock" title="Timeline" tone="purple" />
        <div style={{ display: 'flex', justifyContent: 'space-between', fontSize: 'var(--text-xs)', fontWeight: 600, color: 'var(--text-muted)', marginBottom: 12 }}>{['09:00', '10:00', '11:00', '12:00', '13:00', '14:00', '15:00', '16:00'].map((h) => <span key={h}>{h}</span>)}</div>
        <div style={{ position: 'relative', height: 64, borderRadius: 'var(--radius-xl)', background: 'var(--surface-row)', border: '1px solid var(--border-card)', boxShadow: 'var(--shadow-inner)' }}>
          {BLOCKS.map(([c, left, width, idle], i) => <div key={i} title={CATS[c][0]} style={{ position: 'absolute', top: 4, bottom: 4, left: `${left}%`, width: `${width}%`, borderRadius: 'var(--radius-lg)', background: CATS[c][1], opacity: idle ? 0.5 : 1 }} />)}
        </div>
      </Card>
    </div>
  );
}
