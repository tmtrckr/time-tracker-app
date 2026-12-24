import { invoke } from './utils';

export type Phase = 'off' | 'starting' | 'listening' | 'reopening' | 'restarting' | 'stopping' | 'paused' | 'error';
export type Source = 'mic' | 'system';

export interface DeviceInfo {
  name: string;
  state: 'open' | 'reopening' | 'unavailable';
  silent: boolean;
}

export interface CaptureState {
  enabled: boolean;
  consent_at: string | null;
  running: boolean;
  phase: Phase;
  mic: DeviceInfo | null;
  system: DeviceInfo | null;
  lag_ms_p95: number | null;
  dropped_mic_ms: number;
  dropped_system_ms: number;
  error: { code: string; message: string } | null;
  /** Audio that could not be saved; transcription goes on. */
  warning: string | null;
  malformed_lines: number;
  owner: boolean;
}

export interface CaptureConfig {
  resume_on_launch: boolean;
  /** 0 keeps transcripts for ever. */
  retention_days: number;
  model: string;
  language: string;
  /** Empty: the system default. */
  mic_device: string;
  system_device: string;
  speech_is_activity: boolean;
  save_audio: boolean;
}

export interface DeviceEntry {
  id: string;
  name: string;
}

export interface DeviceList {
  inputs: DeviceEntry[];
  outputs: DeviceEntry[];
}

export type ModelState =
  | { kind: 'not_downloaded' }
  | { kind: 'partial'; bytes: number }
  | { kind: 'downloading' }
  | { kind: 'ready'; disk_bytes: number }
  | { kind: 'corrupt'; message: string };

export interface ModelStatus {
  id: string;
  name: string;
  engine: string;
  languages: string[];
  language_selectable: boolean;
  size_mb: number;
  recommended: boolean;
  licence: string;
  attribution_url: string;
  state: ModelState;
  active: boolean;
  custom: boolean;
}

export interface Segment {
  id: number;
  session_id: number;
  seq: number;
  source: Source;
  started_at_ms: number;
  ended_at_ms: number;
  text: string;
  lang: string;
  activity_id: number | null;
}

export interface ModelProgress {
  id: string;
  done: number;
  total: number;
  finished: boolean;
  error: string | null;
}

export const captureApi = {
  getState: () => invoke<CaptureState>('capture_get_state'),
  acceptConsent: () => invoke<CaptureState>('capture_accept_consent'),
  setEnabled: (enabled: boolean) => invoke<CaptureState>('capture_set_enabled', { enabled }),
  getConfig: () => invoke<CaptureConfig>('capture_get_config'),
  setConfig: (config: CaptureConfig) => invoke<void>('capture_set_config', { config }),
  listDevices: () => invoke<DeviceList>('capture_list_devices'),
  listModels: () => invoke<ModelStatus[]>('capture_list_models'),
  selectModel: (id: string) => invoke<void>('capture_select_model', { id }),
  /** Resolves or rejects when the download ends. */
  downloadModel: (id: string) => invoke<void>('capture_download_model', { id }),
  cancelDownload: (id: string) => invoke<void>('capture_cancel_download', { id }),
  deleteModel: (id: string) => invoke<void>('capture_delete_model', { id }),
  addCustomModel: (name: string, engine: string, path: string) =>
    invoke<string>('capture_add_custom_model', { name, engine, path }),
  getTranscripts: (startMs: number, endMs: number, activityId?: number) =>
    invoke<Segment[]>('capture_get_transcripts', { startMs, endMs, activityId }),
  transcriptCounts: (startMs: number, endMs: number) =>
    invoke<Record<string, number>>('capture_transcript_counts', { startMs, endMs }),
  deleteSession: (id: number) => invoke<void>('capture_delete_session', { id }),
  deleteAll: () => invoke<void>('capture_delete_all'),
};
