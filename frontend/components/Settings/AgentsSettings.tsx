import React, { useState } from 'react';
import { Copy, History } from 'lucide-react';
import { useAgentsActions, useAgentsAudit, useAgentsConfig, useAgentsSetup } from '../../hooks/useAgents';
import type { AgentsSwitches } from '../../services/api/agents';
import { TAURI_REQUIRED_ERROR } from '../../services/api/utils';
import { isTauriAvailable } from '../../utils/tauri';
import { handleApiError, showSuccess } from '../../utils/toast';
import Badge from '../Common/Badge';
import Button from '../Common/Button';
import { ConfirmDialog } from '../Common/Modal';
import { SkeletonCard, SkeletonLoader } from '../Common/SkeletonLoader';
import Toggle from '../Common/Toggle';
import { LoadError, SettingsCard, Warning, labelClass } from './SettingsCard';

const AUDIT_LIMIT = 100;

const codeClass = 'p-3 rounded-lg font-mono text-sm bg-gray-100 dark:bg-gray-900 text-gray-900 dark:text-gray-100';

const copy = async (text: string) => {
  try {
    await navigator.clipboard.writeText(text);
    showSuccess('Copied to clipboard');
  } catch (error) {
    handleApiError(error, 'Failed to copy');
  }
};

const SetupCard: React.FC = () => {
  const { data: setup, error, refetch } = useAgentsSetup();
  const { rotateToken, testConnection } = useAgentsActions();
  const [selected, setSelected] = useState<string | null>(null);
  const [askRotate, setAskRotate] = useState(false);
  const snippet = setup?.snippets.find((s) => s.id === selected) ?? setup?.snippets[0];

  return (
    <SettingsCard title="Connect an Agent">
      {error && <LoadError what="setup details" error={error} onRetry={() => refetch()} />}
      {!setup && !error && <SkeletonLoader lines={4} />}
      {setup && snippet && (
        <>
          {!setup.bridge_found && (
            <Warning>The bridge program (tt-mcp) is not installed next to the app, so agents cannot connect.</Warning>
          )}
          <div className="flex gap-2 flex-wrap" role="group" aria-label="MCP client">
            {setup.snippets.map((s) => (
              <Button
                key={s.id}
                type="button"
                size="sm"
                variant={s.id === snippet.id ? 'primary' : 'secondary'}
                aria-pressed={s.id === snippet.id}
                onClick={() => setSelected(s.id)}
              >
                {s.label}
              </Button>
            ))}
          </div>
          <pre className={`${codeClass} overflow-x-auto`}>{snippet.text}</pre>
          <Button type="button" variant="secondary" size="sm" onClick={() => copy(snippet.text)}>
            <Copy className="w-4 h-4 mr-1" />
            Copy
          </Button>
          <div>
            <p className={labelClass}>Token File</p>
            <p className={`${codeClass} break-all`}>{setup.token_path}</p>
          </div>
          <div className="flex gap-2 flex-wrap">
            <Button type="button" variant="secondary" size="sm" disabled={testConnection.isPending} onClick={() => testConnection.mutate()}>
              {testConnection.isPending ? 'Testing...' : 'Test Connection'}
            </Button>
            <Button type="button" variant="secondary" size="sm" disabled={rotateToken.isPending} onClick={() => setAskRotate(true)}>
              Rotate Token
            </Button>
          </div>
          {testConnection.data && (
            <p
              role="status"
              className={`text-sm ${testConnection.data.ok ? 'text-green-700 dark:text-green-400' : 'text-red-600 dark:text-red-400'}`}
            >
              {testConnection.data.message}
            </p>
          )}
        </>
      )}
      {askRotate && (
        <ConfirmDialog
          title="Rotate Token?"
          confirmLabel="Rotate"
          onConfirm={() => rotateToken.mutate()}
          onClose={() => setAskRotate(false)}
        >
          <p>Bridges using the current token are refused from now on. Clients that read the token file pick up the new one.</p>
        </ConfirmDialog>
      )}
    </SettingsCard>
  );
};

const AuditCard: React.FC = () => {
  const { data: entries, error, refetch } = useAgentsAudit(AUDIT_LIMIT);

  return (
    <SettingsCard title="Recent Agent Calls">
      {error && <LoadError what="the audit log" error={error} onRetry={() => refetch()} />}
      {!entries && !error && <SkeletonLoader lines={3} />}
      {entries?.length === 0 && (
        <div className="text-center py-8 text-gray-600 dark:text-gray-400">
          <History className="w-10 h-10 mx-auto mb-3 text-gray-400 dark:text-gray-500" />
          <p>No agent has called yet</p>
        </div>
      )}
      {entries && entries.length > 0 && (
        <div className="overflow-auto max-h-96">
          <table className="w-full text-sm text-left">
            <thead className="text-xs font-semibold uppercase tracking-wider text-gray-500 dark:text-gray-400">
              <tr>
                <th className="py-2 pr-3">Time</th>
                <th className="py-2 pr-3">Tool</th>
                <th className="py-2 pr-3">Arguments</th>
                <th className="py-2">Result</th>
              </tr>
            </thead>
            <tbody className="text-gray-700 dark:text-gray-300">
              {entries.map((entry, index) => (
                <tr key={`${entry.at_ms}-${index}`} className="border-t border-gray-200 dark:border-gray-700 align-top">
                  <td className="py-2 pr-3 whitespace-nowrap tabular-nums">{new Date(entry.at_ms).toLocaleString()}</td>
                  <td className="py-2 pr-3 font-mono">{entry.tool}</td>
                  <td className="py-2 pr-3 font-mono text-xs break-all">{entry.args_summary}</td>
                  <td className="py-2">
                    <Badge tone={entry.outcome === 'ok' ? 'success' : 'error'}>{entry.outcome}</Badge>
                    <span className="block mt-1 text-xs whitespace-nowrap tabular-nums text-gray-500 dark:text-gray-400">
                      {entry.result_bytes} B
                    </span>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </SettingsCard>
  );
};

export const AgentsSettings: React.FC = () => {
  const { data: config, error, refetch } = useAgentsConfig();
  const { setConfig } = useAgentsActions();

  if (!isTauriAvailable()) return <Warning>{TAURI_REQUIRED_ERROR}</Warning>;
  if (error) return <LoadError what="agent settings" error={error} onRetry={() => refetch()} />;
  if (!config) return <SkeletonCard />;

  const change = (patch: Partial<AgentsSwitches>) => setConfig.mutate({ ...config, ...patch });

  return (
    <div className="space-y-6">
      <SettingsCard title="Agent Access">
        <Toggle
          checked={config.enabled}
          onChange={(enabled) => change({ enabled })}
          disabled={setConfig.isPending}
          label="Allow Agents to Connect"
          description="AI agents on this computer can read your tracked time over MCP, including window titles and websites"
        />
        <Toggle
          checked={config.transcripts}
          onChange={(transcripts) => change({ transcripts })}
          disabled={setConfig.isPending || !config.enabled}
          label="Allow Agents to Read Transcripts"
          description="What you and other people said becomes readable, and the agent may send it to its provider"
        />
        <Toggle
          checked={config.write}
          onChange={(write) => change({ write })}
          disabled={setConfig.isPending || !config.enabled}
          label="Allow Agents to Change Data"
          description="Pause and resume tracking, add manual entries and set categories. Agents cannot delete anything"
        />
        {config.enabled && !config.listening && (
          <Warning>Not listening: another TimeTracker instance serves agents.</Warning>
        )}
      </SettingsCard>
      <SetupCard />
      <AuditCard />
    </div>
  );
};
