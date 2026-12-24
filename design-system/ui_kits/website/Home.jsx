import React from 'react';
import { Icon } from '../../components/core/Icon.jsx';

const wrap = { maxWidth: 1152, margin: '0 auto', padding: '0 16px' };
const h2 = { fontSize: 36, lineHeight: '40px', fontWeight: 700, textAlign: 'center', marginBottom: 48 };
const cta = { border: 0, borderRadius: 'var(--radius-lg)', padding: '16px 32px', fontSize: 18, fontWeight: 600, background: 'var(--primary-600)', color: '#fff', boxShadow: 'var(--shadow-lg)' };
const box = { background: 'var(--surface-card)', border: '1px solid var(--border-card)', borderRadius: 'var(--radius-lg)', padding: 24 };

export function Home() {
  return (
    <div style={{ background: 'var(--surface-card)' }}>
      <header style={{ boxShadow: 'var(--shadow-sm)' }}><nav style={{ ...wrap, display: 'flex', alignItems: 'center', gap: 32, padding: 16, color: 'var(--text-body)' }}>
        <span style={{ display: 'flex', alignItems: 'center', gap: 8, marginRight: 'auto', fontSize: 20, fontWeight: 700, color: 'var(--text-strong)' }}><Icon name="Timer" size={24} style={{ color: 'var(--primary-600)' }} />TimeTracker</span>
        {['Home', 'Features', 'Screenshots', 'Download'].map((l) => <span key={l}>{l}</span>)}<Icon name="Store" /><Icon name="BookOpen" /><span>FAQ</span>
        <span style={{ ...cta, padding: '8px 16px', fontSize: 16, fontWeight: 400, boxShadow: 'none' }}>View on GitHub</span>
      </nav></header>
      <section style={{ ...wrap, display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 48, alignItems: 'center', padding: '64px 16px' }}>
        <div>
          <h1 style={{ fontSize: 60, lineHeight: 1.25, margin: 0 }}>Never Lose Billable<span style={{ display: 'block', color: 'var(--primary-600)' }}>Time Again</span></h1>
          <p style={{ fontSize: 20, lineHeight: 1.625, color: 'var(--text-muted)', margin: '24px 0' }}>Desktop application for automatic time tracking with professional billing features. Works locally, protects your privacy.</p>
          <div style={{ display: 'flex', gap: 16 }}><button style={cta}>Download Now</button><button style={{ ...cta, background: 'transparent', color: 'var(--text-body)', border: '2px solid var(--border-field)', boxShadow: 'none' }}>View on GitHub</button></div>
        </div>
        <img src="../../assets/screenshots/reports.png" alt="TimeTracker Reports" style={{ width: '100%', borderRadius: 8, boxShadow: 'var(--shadow-2xl)', border: '1px solid var(--border-card)' }} />
      </section>
      <section style={{ background: 'var(--surface-app)', padding: '64px 0' }}><div style={wrap}>
        <h2 style={h2}>Powerful Features</h2>
        <div style={{ display: 'grid', gridTemplateColumns: 'repeat(3, 1fr)', gap: 24 }}>
          {[['Clock', 'Automatic Tracking', 'Tracks active window (application + title) using native APIs for maximum performance'], ['Zap', 'Performance', '10-100x faster than competitors using native APIs. Minimal resource usage (<50MB RAM)'], ['Coffee', 'Smart Idle Detection', 'Detects inactivity and prompts for activity classification']].map(([i, t, d]) => (
            <div key={t} style={box}><Icon name={i} size={32} style={{ color: 'var(--primary-600)', marginBottom: 12 }} /><h3 style={{ fontSize: 18, marginBottom: 8 }}>{t}</h3><p style={{ fontSize: 14, color: 'var(--text-muted)' }}>{d}</p></div>
          ))}
        </div>
      </div></section>
      <footer style={{ background: 'var(--gray-900)', color: 'var(--gray-400)', padding: '48px 16px', fontSize: 14 }}><div style={wrap}>© 2026 TimeTracker. All rights reserved.</div></footer>
    </div>
  );
}
