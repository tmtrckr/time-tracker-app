import React, { useEffect, useState } from 'react';
import {
  useCaptureActions,
  useCaptureConfig,
  useCaptureDevices,
  useCaptureModels,
  useCaptureState,
  useDeleteAllTranscripts,
} from '../../hooks/useCapture';
import type { CaptureConfig, CaptureState, DeviceEntry, DeviceInfo, Phase } from '../../services/api/capture';
import { showSuccess } from '../../utils/toast';
import { isTauriAvailable } from '../../utils/tauri';
import { TAURI_REQUIRED_ERROR } from '../../services/api/utils';
import Badge, { type BadgeTone } from '../Common/Badge';
import Button from '../Common/Button';
import { ConfirmDialog } from '../Common/Modal';
import { SkeletonCard } from '../Common/SkeletonLoader';
import Toggle from '../Common/Toggle';
import { ConsentDialog } from './ConsentDialog';
import { ModelCatalog } from './ModelCatalog';
import { LoadError, SettingsCard, Warning, fieldClass, helpClass, labelClass } from './SettingsCard';

const PHASES: Record<Phase, { label: string; tone: BadgeTone }> = {
  off: { label: 'Off', tone: 'neutral' },
  starting: { label: 'Starting', tone: 'info' },
  listening: { label: 'Listening', tone: 'success' },
  reopening: { label: 'Reopening device', tone: 'info' },
  restarting: { label: 'Restarting', tone: 'info' },
  stopping: { label: 'Stopping', tone: 'info' },
  paused: { label: 'Paused', tone: 'neutral' },
  error: { label: 'Error', tone: 'error' },
};

const DeviceLine: React.FC<{ label: string; device: DeviceInfo | null; droppedMs: number }> = ({ label, device, droppedMs }) => (
  <div className="flex items-center justify-between gap-3 flex-wrap text-sm">
    <span className="text-gray-700 dark:text-gray-300 min-w-0">
      <span className="font-medium">{label}</span>
      {device?.name && <span className="text-gray-500 dark:text-gray-400"> · {device.name}</span>}
    </span>
    <span className="flex gap-2">
      <Badge tone={device?.state === 'open' ? 'success' : device?.state === 'reopening' ? 'info' : 'warning'}>
        {device?.state === 'open' ? 'Open' : device?.state === 'reopening' ? 'Reopening' : 'Unavailable'}
      </Badge>
      {device?.silent && <Badge tone="warning">No sound</Badge>}
      {droppedMs > 0 && <Badge tone="warning">{(droppedMs / 1000).toFixed(1)}s dropped</Badge>}
    </span>
  </div>
);

interface StatusCardProps {
  state: CaptureState;
  pending: boolean;
  onToggle: (enabled: boolean) => void;
}

const StatusCard: React.FC<StatusCardProps> = ({ state, pending, onToggle }) => {
  const phase = PHASES[state.phase];
  const listening = state.phase === 'listening';
  const systemMissing = listening && (!state.system || state.system.state === 'unavailable');
  const micMissing = listening && (!state.mic || state.mic.state === 'unavailable');

  return (
    <SettingsCard title="Status" aside={<Badge tone={phase.tone}>{phase.label}</Badge>}>
      <Toggle
        checked={state.enabled}
        onChange={onToggle}
        disabled={pending || !state.owner}
        label="Transcription"
        description="Turn what you say and hear into text on this computer"
      />
      {!state.owner && <Warning>Another TimeTracker instance is in charge of transcription.</Warning>}
      {state.phase === 'paused' && (
        <p className="text-sm text-gray-600 dark:text-gray-400">Paused with tracking. It resumes when you resume tracking.</p>
      )}
      {state.error && (
        <Warning>
          <p className="break-words">{state.error.message}</p>
          {state.enabled && (
            <Button type="button" variant="secondary" size="sm" className="mt-2" disabled={pending} onClick={() => onToggle(true)}>
              Retry
            </Button>
          )}
        </Warning>
      )}
      {state.warning && (
        <Warning>
          <p className="break-words">Audio is not being saved: {state.warning}</p>
        </Warning>
      )}
      {systemMissing && !micMissing && <Warning>System audio unavailable — recording microphone only.</Warning>}
      {micMissing && !systemMissing && <Warning>Microphone unavailable — recording system audio only.</Warning>}
      {micMissing && systemMissing && <Warning>No audio device is available. TimeTracker keeps trying.</Warning>}
      {state.running && (
        <div className="space-y-2">
          <DeviceLine label="Microphone" device={state.mic} droppedMs={state.dropped_mic_ms} />
          <DeviceLine label="System audio" device={state.system} droppedMs={state.dropped_system_ms} />
          {(state.lag_ms_p95 !== null || state.malformed_lines > 0) && (
            <p className="text-xs text-gray-500 dark:text-gray-400">
              {[
                state.lag_ms_p95 !== null && `Text delay (95th percentile): ${(state.lag_ms_p95 / 1000).toFixed(1)}s`,
                state.malformed_lines > 0 && `${state.malformed_lines} unreadable messages from the speech process`,
              ]
                .filter(Boolean)
                .join(' · ')}
            </p>
          )}
        </div>
      )}
    </SettingsCard>
  );
};

const DeviceSelect: React.FC<{ label: string; value: string; devices: DeviceEntry[]; onChange: (id: string) => void }> = ({
  label,
  value,
  devices,
  onChange,
}) => (
  <label className="block">
    <span className={labelClass}>{label}</span>
    <select className={fieldClass} value={value} onChange={(e) => onChange(e.target.value)}>
      <option value="">Default</option>
      {value && !devices.some((d) => d.id === value) && <option value={value}>Selected device (not connected)</option>}
      {devices.map((device) => (
        <option key={device.id} value={device.id}>{device.name}</option>
      ))}
    </select>
  </label>
);

const DevicesCard: React.FC<{ config: CaptureConfig; onChange: (patch: Partial<CaptureConfig>) => void }> = ({ config, onChange }) => {
  const { data: devices, error, refetch, isFetching } = useCaptureDevices();

  return (
    <SettingsCard
      title="Devices"
      aside={
        <Button type="button" variant="secondary" size="sm" disabled={isFetching} onClick={() => refetch()}>
          Refresh
        </Button>
      }
    >
      {error && <LoadError what="audio devices" error={error} onRetry={() => refetch()} />}
      <DeviceSelect
        label="Microphone (me)"
        value={config.mic_device}
        devices={devices?.inputs ?? []}
        onChange={(mic_device) => onChange({ mic_device })}
      />
      <DeviceSelect
        label="System Audio (them)"
        value={config.system_device}
        devices={devices?.outputs ?? []}
        onChange={(system_device) => onChange({ system_device })}
      />
      {navigator.userAgent.includes('Mac') && (
        <p className={helpClass}>
          macOS asks for permission to use the microphone and to record system audio. If you denied it, allow TimeTracker in System
          Settings → Privacy &amp; Security. System audio needs macOS 14.6 or later
        </p>
      )}
    </SettingsCard>
  );
};

const BehaviourCard: React.FC<{ config: CaptureConfig; onChange: (patch: Partial<CaptureConfig>) => void }> = ({ config, onChange }) => {
  const [days, setDays] = useState(String(config.retention_days));
  const [shorten, setShorten] = useState<number | null>(null);
  useEffect(() => setDays(String(config.retention_days)), [config.retention_days]);

  // Saved when the field is left: a shorter period deletes transcripts at once, so it is confirmed first.
  const commit = () => {
    const next = Number(days);
    const current = config.retention_days;
    if (days.trim() === '' || !Number.isInteger(next) || next < 0 || next === current) {
      setDays(String(current));
    } else if (next > 0 && (current === 0 || next < current)) {
      setShorten(next);
    } else {
      onChange({ retention_days: next });
    }
  };

  return (
    <SettingsCard title="Behaviour">
      <Toggle
        checked={config.speech_is_activity}
        onChange={(speech_is_activity) => onChange({ speech_is_activity })}
        label="Count Speech as Activity"
        description="Talking or listening to others keeps you from being marked idle"
      />
      <Toggle
        checked={config.resume_on_launch}
        onChange={(resume_on_launch) => onChange({ resume_on_launch })}
        label="Resume on Launch"
        description="Start listening again when the app starts, if it was on"
      />
      <Toggle
        checked={config.save_audio}
        onChange={(save_audio) => onChange({ save_audio })}
        label="Save Audio"
        description="Keep the sound of each phrase, yours and other people's, unencrypted in the “audio” folder of TimeTracker's data directory. Kept even when a phrase gives no text, and deleted with the transcripts"
      />
      <label className="block">
        <span className={labelClass}>Keep Transcripts (days)</span>
        <input
          type="number"
          min={0}
          step={1}
          className={fieldClass}
          value={days}
          onChange={(e) => setDays(e.target.value)}
          onBlur={commit}
          onKeyDown={(e) => e.key === 'Enter' && e.currentTarget.blur()}
        />
        <p className={helpClass}>Older transcripts and saved audio are deleted daily. 0 keeps them forever</p>
      </label>
      {shorten !== null && (
        <ConfirmDialog
          title="Delete Older Transcripts?"
          confirmLabel={`Keep ${shorten} days`}
          onConfirm={() => onChange({ retention_days: shorten })}
          onClose={() => {
            setShorten(null);
            setDays(String(config.retention_days));
          }}
        >
          <p>Transcripts and saved audio older than {shorten} days are deleted now. This cannot be undone.</p>
        </ConfirmDialog>
      )}
    </SettingsCard>
  );
};

export const TranscriptionSettings: React.FC = () => {
  const state = useCaptureState();
  const config = useCaptureConfig();
  const models = useCaptureModels();
  const { setEnabled, setConfig } = useCaptureActions();
  const deleteAll = useDeleteAllTranscripts();
  const [askConsent, setAskConsent] = useState(false);
  const [askDelete, setAskDelete] = useState(false);

  if (!isTauriAvailable()) return <Warning>{TAURI_REQUIRED_ERROR}</Warning>;

  const error = state.error ?? config.error;
  if (error) {
    return <LoadError what="transcription settings" error={error} onRetry={() => { state.refetch(); config.refetch(); }} />;
  }
  if (!state.data || !config.data) {
    return (
      <div className="space-y-6">
        <SkeletonCard />
        <SkeletonCard />
      </div>
    );
  }

  const current = config.data;
  const change = (patch: Partial<CaptureConfig>) => setConfig.mutate({ ...current, ...patch });

  return (
    <div className="space-y-6">
      <StatusCard
        state={state.data}
        pending={setEnabled.isPending}
        onToggle={(enabled) => {
          if (enabled && !state.data.consent_at) setAskConsent(true);
          else setEnabled.mutate({ enabled });
        }}
      />
      <DevicesCard config={current} onChange={change} />
      <ModelCatalog config={current} onLanguageChange={(language) => change({ language })} />
      <BehaviourCard config={current} onChange={change} />
      <SettingsCard title="Data">
        <p className="text-sm text-gray-600 dark:text-gray-400">
          Transcripts are stored in TimeTracker's database on this computer. Deleting them all also deletes all saved audio,
          including recordings that have no transcript line
        </p>
        <Button type="button" variant="danger" disabled={deleteAll.isPending} onClick={() => setAskDelete(true)}>
          {deleteAll.isPending ? 'Deleting...' : 'Delete All Transcripts'}
        </Button>
      </SettingsCard>

      {askConsent && (
        <ConsentDialog
          retentionDays={current.retention_days}
          model={models.data?.find((m) => m.active)}
          onAccept={() => setEnabled.mutate({ enabled: true, consent: true })}
          onClose={() => setAskConsent(false)}
        />
      )}
      {askDelete && (
        <ConfirmDialog
          title="Delete All Transcripts?"
          confirmLabel="Delete All"
          onConfirm={() => deleteAll.mutate(undefined, { onSuccess: () => showSuccess('All transcripts deleted') })}
          onClose={() => setAskDelete(false)}
        >
          <p>Every transcript and saved recording on this computer is deleted. This cannot be undone.</p>
        </ConfirmDialog>
      )}
    </div>
  );
};
