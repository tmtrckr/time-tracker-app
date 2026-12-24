import React from 'react';
import { Card } from '../../components/core/Card.jsx';
import { Button } from '../../components/core/Button.jsx';
import { Toggle } from '../../components/forms/Toggle.jsx';
import { Input } from '../../components/forms/Input.jsx';
import { Select } from '../../components/forms/Select.jsx';
import { Badge } from '../../components/data/Badge.jsx';
import { Callout } from '../../components/feedback/Callout.jsx';
import { Confirm } from './Transcripts.jsx';

/** The titled card every Settings tab stacks (Settings/SettingsCard.tsx). */
export function SettingsCard({ title, aside, children }) {
  return (
    <Card>
      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 12, marginBottom: 16 }}>
        <h3 style={{ fontSize: 'var(--text-lg)', lineHeight: 'var(--leading-lg)', fontWeight: 600 }}>{title}</h3>
        {aside}
      </div>
      <div style={{ display: 'grid', gap: 16 }}>{children}</div>
    </Card>
  );
}

const muted = { fontSize: 'var(--text-sm)', color: 'var(--text-muted)' };
const DeviceLine = ({ label, name }) => (
  <div style={{ display: 'flex', justifyContent: 'space-between', gap: 12, fontSize: 'var(--text-sm)' }}>
    <span style={{ color: 'var(--text-body)' }}><b style={{ fontWeight: 500 }}>{label}</b><span style={{ color: 'var(--text-subtle)' }}> · {name}</span></span>
    <Badge tone="success">Open</Badge>
  </div>
);
const Model = ({ name, meta, badges, actions, percent }) => (
  <li style={{ padding: 16, borderRadius: 'var(--radius-lg)', background: 'var(--surface-row)' }}>
    <div style={{ display: 'flex', justifyContent: 'space-between', gap: 12, flexWrap: 'wrap' }}>
      <div>
        <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}><span style={{ fontWeight: 500 }}>{name}</span>{badges}</div>
        <p style={{ ...muted, marginTop: 4 }}>{meta}</p>
      </div>
      <div style={{ display: 'flex', gap: 8, alignItems: 'flex-start' }}>{actions}</div>
    </div>
    {percent !== undefined && (
      <div style={{ marginTop: 12 }}>
        <div className="tt-prog__track" role="progressbar" aria-valuenow={percent} style={{ background: 'var(--border-card)' }}><div className="tt-prog__fill" style={{ width: `${percent}%`, background: 'var(--accent)' }} /></div>
        <p style={{ fontSize: 'var(--text-xs)', color: 'var(--text-subtle)', marginTop: 4 }}>84 MB of 200 MB ({percent}%)</p>
      </div>
    )}
  </li>
);

export function Transcription() {
  const [on, setOn] = React.useState(false);
  const [speech, setSpeech] = React.useState(true);
  const [resume, setResume] = React.useState(false);
  const [ask, setAsk] = React.useState(null);
  return (
    <>
      <SettingsCard title="Status" aside={<Badge tone={on ? 'success' : 'neutral'}>{on ? 'Listening' : 'Off'}</Badge>}>
        <Toggle checked={on} onChange={(v) => (v ? setAsk('consent') : setOn(false))} label="Transcription" description="Turn what you say and hear into text on this computer. Audio is not saved" />
        {on && <div style={{ display: 'grid', gap: 8 }}><DeviceLine label="Microphone" name="Headset Microphone" /><DeviceLine label="System audio" name="Speakers" /></div>}
      </SettingsCard>
      <SettingsCard title="Devices" aside={<Button variant="secondary" size="sm">Refresh</Button>}>
        <Select label="Microphone (me)" options={[{ value: '', label: 'Default' }]} />
        <Select label="System Audio (them)" options={[{ value: '', label: 'Default' }]} />
      </SettingsCard>
      <SettingsCard title="Model">
        <ul style={{ display: 'grid', gap: 12 }}>
          <Model name="Parakeet" meta="200 MB · English only · parakeet" badges={<><Badge tone="info">Recommended</Badge><Badge tone="success">Active</Badge></>} actions={<Button variant="secondary" size="sm">Delete (210 MB)</Button>} />
          <Model name="Moonshine" meta="120 MB · English only · moonshine" actions={<Button variant="secondary" size="sm">Cancel</Button>} percent={42} />
        </ul>
        <details><summary style={{ cursor: 'pointer', fontSize: 'var(--text-sm)', fontWeight: 500, color: 'var(--text-body)' }}>Add a Custom Local Model</summary></details>
      </SettingsCard>
      <SettingsCard title="Behaviour">
        <Toggle checked={speech} onChange={setSpeech} label="Count Speech as Activity" description="Talking or listening to others keeps you from being marked idle" />
        <Toggle checked={resume} onChange={setResume} label="Resume on Launch" description="Start listening again when the app starts, if it was on" />
        <Input label="Keep Transcripts (days)" type="number" min={0} defaultValue={30} help="Older transcripts are deleted daily. 0 keeps them forever" />
      </SettingsCard>
      <SettingsCard title="Data">
        <p style={muted}>Transcripts are stored in TimeTracker's database on this computer</p>
        <div><Button variant="danger" onClick={() => setAsk('delete')}>Delete All Transcripts</Button></div>
      </SettingsCard>
      {ask === 'consent' && (
        <Confirm title="Turn on transcription?" label="I understand, turn on" cancel="Not now" variant="primary" onClose={() => setAsk(null)} onConfirm={() => { setOn(true); setAsk(null); }}>
          <p>TimeTracker will listen to your <strong>microphone</strong> ("me") and your computer's <strong>sound output</strong> ("them") and turn speech into text on this computer.</p>
          <p>Audio is not saved; only the text is, in TimeTracker's local database, for 30 days (changeable).</p>
          <p>Other people's speech will be recorded as text: <strong>tell them, and get their consent where the law requires it.</strong></p>
          <p>A tray indicator shows when it is listening.</p>
        </Confirm>
      )}
      {ask === 'delete' && <Confirm title="Delete All Transcripts?" label="Delete All" onClose={() => setAsk(null)}><p>Every transcript on this computer is deleted. This cannot be undone.</p></Confirm>}
    </>
  );
}

const code = { padding: 12, borderRadius: 'var(--radius-lg)', fontFamily: 'var(--font-mono)', fontSize: 'var(--text-sm)', background: 'var(--surface-sunken)', margin: 0, overflowX: 'auto' };
const cell = { padding: '8px 12px 8px 0', textAlign: 'left', verticalAlign: 'top' };

export function Agents() {
  const [s, setS] = React.useState({ enabled: true, transcripts: false, write: false });
  const set = (k) => (v) => setS({ ...s, [k]: v });
  const [client, setClient] = React.useState('Claude Code');
  return (
    <>
      <SettingsCard title="Agent Access">
        <Toggle checked={s.enabled} onChange={set('enabled')} label="Allow Agents to Connect" description="AI agents on this computer can read your tracked time over MCP, including window titles and websites" />
        <Toggle checked={s.transcripts} onChange={set('transcripts')} disabled={!s.enabled} label="Allow Agents to Read Transcripts" description="What you and other people said becomes readable, and the agent may send it to its provider" />
        <Toggle checked={s.write} onChange={set('write')} disabled={!s.enabled} label="Allow Agents to Change Data" description="Pause and resume tracking, add manual entries and set categories. Agents cannot delete anything" />
      </SettingsCard>
      <SettingsCard title="Connect an Agent">
        <div style={{ display: 'flex', gap: 8 }}>{['Claude Code', 'Cursor'].map((c) => <Button key={c} size="sm" variant={c === client ? 'primary' : 'secondary'} onClick={() => setClient(c)}>{c}</Button>)}</div>
        <pre style={code}>{'{ "mcpServers": { "timetracker": { "command": "tt-mcp" } } }'}</pre>
        <div><Button variant="secondary" size="sm">Copy</Button></div>
        <div><p className="tt-field__label">Token File</p><p style={code}>~/TimeTracker/agent-token</p></div>
        <div style={{ display: 'flex', gap: 8 }}><Button variant="secondary" size="sm">Test Connection</Button><Button variant="secondary" size="sm">Rotate Token</Button></div>
      </SettingsCard>
      <SettingsCard title="Recent Agent Calls">
        <table style={{ width: '100%', borderCollapse: 'collapse', fontSize: 'var(--text-sm)', color: 'var(--text-body)' }}>
          <thead><tr>{['Time', 'Tool', 'Arguments', 'Result'].map((h) => <th key={h} className="tt-stat__label" style={cell}>{h}</th>)}</tr></thead>
          <tbody>
            {[['12/24/2026, 2:05:11 PM', 'get_summary', 'range=today', 'ok', '812 B'], ['12/24/2026, 2:04:52 PM', 'get_transcripts', 'range=today', 'denied', '96 B']].map(([at, tool, args, out, size]) => (
              <tr key={at} style={{ borderTop: '1px solid var(--border-card)' }}>
                <td style={{ ...cell, fontVariantNumeric: 'tabular-nums' }}>{at}</td>
                <td style={{ ...cell, fontFamily: 'var(--font-mono)' }}>{tool}</td>
                <td style={{ ...cell, fontFamily: 'var(--font-mono)', fontSize: 'var(--text-xs)' }}>{args}</td>
                <td style={cell}><Badge tone={out === 'ok' ? 'success' : 'error'}>{out}</Badge><span style={{ display: 'block', marginTop: 4, fontSize: 'var(--text-xs)', color: 'var(--text-subtle)' }}>{size}</span></td>
              </tr>
            ))}
          </tbody>
        </table>
      </SettingsCard>
    </>
  );
}
