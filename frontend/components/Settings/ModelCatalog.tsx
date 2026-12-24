import React, { useState } from 'react';
import { useCaptureActions, useCaptureModels } from '../../hooks/useCapture';
import type { CaptureConfig, ModelProgress, ModelStatus } from '../../services/api/capture';
import Badge from '../Common/Badge';
import Button from '../Common/Button';
import { ConfirmDialog } from '../Common/Modal';
import { SkeletonLoader } from '../Common/SkeletonLoader';
import { LoadError, SettingsCard, Warning, fieldClass, helpClass, labelClass } from './SettingsCard';

/** The engines `tt-hear` can load (`MODEL_ENGINES` in capture-proto). */
const ENGINES = ['parakeet', 'moonshine', 'sensevoice'];

const megabytes = (bytes: number) => `${Math.round(bytes / 1_000_000)} MB`;

const languageNames = new Intl.DisplayNames(['en'], { type: 'language' });
const languageName = (code: string) => languageNames.of(code) ?? code;

function languagesText(model: ModelStatus): string {
  if (model.custom) return 'custom';
  if (model.languages.length > 5) return `${model.languages.length} languages`;
  const names = model.languages.map(languageName).join(', ');
  return model.languages.length === 1 ? `${names} only` : names;
}

type Confirm = { model: ModelStatus; action: 'download' | 'delete' };

interface RowProps {
  model: ModelStatus;
  progress?: ModelProgress;
  downloadPending: boolean;
  onConfirm: (confirm: Confirm) => void;
  onUse: (id: string) => void;
  onCancel: (id: string) => void;
}

const ModelRow: React.FC<RowProps> = ({ model, progress, downloadPending, onConfirm, onUse, onCancel }) => {
  const { state } = model;
  const running = state.kind === 'downloading' || (progress !== undefined && !progress.finished) || downloadPending;
  const percent = progress && progress.total > 0 ? Math.min(100, Math.round((progress.done / progress.total) * 100)) : 0;

  return (
    <li className="p-3 sm:p-4 rounded-lg bg-gray-50 dark:bg-gray-900">
      <div className="flex items-start justify-between gap-3 flex-wrap">
        <div className="min-w-0">
          <div className="flex items-center gap-2 flex-wrap">
            <span className="font-medium text-gray-900 dark:text-white">{model.name}</span>
            {model.recommended && <Badge tone="info">Recommended</Badge>}
            {model.active && <Badge tone="success">Active</Badge>}
          </div>
          <p className="text-sm text-gray-600 dark:text-gray-400 mt-1">
            {[model.size_mb > 0 && `${model.size_mb} MB`, languagesText(model), model.engine].filter(Boolean).join(' · ')}
          </p>
          {model.licence && (
            <p className="text-xs text-gray-500 dark:text-gray-400 mt-1">
              {model.attribution_url ? (
                <a href={model.attribution_url} target="_blank" rel="noreferrer" className="hover:underline">
                  {model.licence}
                </a>
              ) : (
                model.licence
              )}
            </p>
          )}
          {state.kind === 'corrupt' && <p className="text-sm text-red-600 dark:text-red-400 mt-1 break-words">{state.message}</p>}
        </div>

        <div className="flex gap-2 flex-wrap">
          {running ? (
            <Button type="button" variant="secondary" size="sm" onClick={() => onCancel(model.id)}>
              Cancel
            </Button>
          ) : (
            <>
              {(state.kind === 'not_downloaded' || state.kind === 'partial') && !model.custom && (
                <Button type="button" size="sm" onClick={() => onConfirm({ model, action: 'download' })}>
                  {state.kind === 'partial' ? 'Resume Download' : 'Download'}
                </Button>
              )}
              {state.kind === 'ready' && !model.active && (
                <Button type="button" size="sm" onClick={() => onUse(model.id)}>
                  Use
                </Button>
              )}
              {(state.kind !== 'not_downloaded' || model.custom) && (
                <Button type="button" variant="secondary" size="sm" onClick={() => onConfirm({ model, action: 'delete' })}>
                  {model.custom ? 'Remove' : state.kind === 'ready' ? `Delete (${megabytes(state.disk_bytes)})` : 'Delete'}
                </Button>
              )}
            </>
          )}
        </div>
      </div>

      {running && (
        <div className="mt-3">
          <div
            role="progressbar"
            aria-label={`Downloading ${model.name}`}
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={percent}
            className="h-2.5 rounded-full overflow-hidden bg-gray-200 dark:bg-gray-700"
          >
            <div className="h-full bg-primary-600 dark:bg-primary-500 transition-all duration-700 ease-out" style={{ width: `${percent}%` }} />
          </div>
          <p className="text-xs text-gray-500 dark:text-gray-400 mt-1">
            {progress && progress.total > 0 ? `${megabytes(progress.done)} of ${megabytes(progress.total)} (${percent}%)` : 'Starting download...'}
          </p>
        </div>
      )}
    </li>
  );
};

const CustomModelForm: React.FC = () => {
  const { addCustomModel } = useCaptureActions();
  const [name, setName] = useState('');
  const [engine, setEngine] = useState(ENGINES[0]);
  const [path, setPath] = useState('');

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    addCustomModel.mutate(
      { name: name.trim(), engine, path: path.trim() },
      {
        onSuccess: () => {
          setName('');
          setPath('');
        },
      },
    );
  };

  return (
    <details>
      <summary className="cursor-pointer text-sm font-medium text-gray-700 dark:text-gray-300">Add a Custom Local Model</summary>
      <form onSubmit={submit} className="mt-3 space-y-3">
        <div className="grid gap-3 sm:grid-cols-2">
          <label>
            <span className={labelClass}>Name</span>
            <input className={fieldClass} value={name} onChange={(e) => setName(e.target.value)} required />
          </label>
          <label>
            <span className={labelClass}>Engine</span>
            <select className={fieldClass} value={engine} onChange={(e) => setEngine(e.target.value)}>
              {ENGINES.map((id) => (
                <option key={id} value={id}>{id}</option>
              ))}
            </select>
          </label>
        </div>
        <label className="block">
          <span className={labelClass}>Folder Path</span>
          <input className={`${fieldClass} font-mono text-sm`} value={path} onChange={(e) => setPath(e.target.value)} required />
          <p className={helpClass}>The folder that already holds the model files. TimeTracker only reads it</p>
        </label>
        <Button type="submit" variant="secondary" size="sm" disabled={addCustomModel.isPending || !name.trim() || !path.trim()}>
          {addCustomModel.isPending ? 'Adding...' : 'Add Model'}
        </Button>
      </form>
    </details>
  );
};

interface ModelCatalogProps {
  config: CaptureConfig;
  onLanguageChange: (language: string) => void;
}

export const ModelCatalog: React.FC<ModelCatalogProps> = ({ config, onLanguageChange }) => {
  const { data: models, progress, error, isLoading, refetch } = useCaptureModels();
  const { selectModel, downloadModel, cancelDownload, deleteModel } = useCaptureActions();
  const [confirm, setConfirm] = useState<Confirm | null>(null);
  // Downloads started from this view; the mutation alone only remembers the last one.
  const [pending, setPending] = useState<ReadonlySet<string>>(new Set());
  const active = models?.find((m) => m.active);

  const download = async (id: string) => {
    setPending((ids) => new Set(ids).add(id));
    try {
      await downloadModel.mutateAsync(id);
    } catch {
      // Reported by the mutation.
    } finally {
      setPending((ids) => {
        const rest = new Set(ids);
        rest.delete(id);
        return rest;
      });
    }
  };

  return (
    <SettingsCard title="Model">
      {isLoading && <SkeletonLoader lines={4} />}
      {error && <LoadError what="models" error={error} onRetry={() => refetch()} />}
      {models && (
        <ul className="space-y-3">
          {models.map((model) => (
            <ModelRow
              key={model.id}
              model={model}
              progress={progress[model.id]}
              downloadPending={pending.has(model.id)}
              onConfirm={setConfirm}
              onUse={(id) => selectModel.mutate(id)}
              onCancel={(id) => cancelDownload.mutate(id)}
            />
          ))}
        </ul>
      )}
      {active && !active.custom && active.state.kind !== 'ready' && (
        <Warning>The active model is not downloaded yet, so nothing can be transcribed.</Warning>
      )}
      {active?.language_selectable && (
        <label className="block">
          <span className={labelClass}>Language</span>
          <select className={fieldClass} value={config.language} onChange={(e) => onLanguageChange(e.target.value)}>
            <option value="auto">Auto</option>
            {active.languages.map((code) => (
              <option key={code} value={code}>{languageName(code)}</option>
            ))}
          </select>
        </label>
      )}
      <CustomModelForm />

      {confirm?.action === 'download' && (
        <ConfirmDialog
          title="Download Model?"
          confirmLabel={`Download ${confirm.model.size_mb} MB`}
          variant="primary"
          onConfirm={() => download(confirm.model.id)}
          onClose={() => setConfirm(null)}
        >
          <p>
            {confirm.model.name} is about {confirm.model.size_mb} MB and is stored on this computer.
          </p>
          <p>Licence: {confirm.model.licence}</p>
        </ConfirmDialog>
      )}
      {confirm?.action === 'delete' && (
        <ConfirmDialog
          title={confirm.model.custom ? 'Remove Model?' : 'Delete Model?'}
          confirmLabel={confirm.model.custom ? 'Remove' : 'Delete'}
          onConfirm={() => deleteModel.mutate(confirm.model.id)}
          onClose={() => setConfirm(null)}
        >
          <p>
            {confirm.model.custom
              ? `${confirm.model.name} is removed from the list. Its files stay where they are.`
              : `The downloaded files of ${confirm.model.name} are deleted.`}
          </p>
          {confirm.model.active && <p>This is the active model: transcription cannot run without it.</p>}
        </ConfirmDialog>
      )}
    </SettingsCard>
  );
};
