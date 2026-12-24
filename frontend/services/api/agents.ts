import { invoke } from './utils';

export interface AgentsSwitches {
  enabled: boolean;
  transcripts: boolean;
  write: boolean;
}

export interface AgentsConfig extends AgentsSwitches {
  /** False when off, or when another TimeTracker instance serves agents. */
  listening: boolean;
}

export interface SetupInfo {
  bridge_path: string;
  bridge_found: boolean;
  token_path: string;
  snippets: { id: string; label: string; text: string }[];
}

export interface AuditEntry {
  at_ms: number;
  tool: string;
  args_summary: string;
  result_bytes: number;
  outcome: string;
}

export const agentsApi = {
  getConfig: () => invoke<AgentsConfig>('agents_get_config'),
  setConfig: ({ enabled, transcripts, write }: AgentsSwitches) =>
    invoke<AgentsConfig>('agents_set_config', { enabled, transcripts, write }),
  rotateToken: () => invoke<void>('agents_rotate_token'),
  setupInfo: () => invoke<SetupInfo>('agents_setup_info'),
  testConnection: () => invoke<{ ok: boolean; message: string }>('agents_test_connection'),
  getAudit: (limit: number) => invoke<AuditEntry[]>('agents_get_audit', { limit }),
};
