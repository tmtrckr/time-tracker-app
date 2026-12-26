import React, { useEffect, useRef, useState } from 'react';
import { formatDuration, formatDurationCompact } from '../../utils/format';
import Button from '../Common/Button';
import { usePinnedCategories } from '../../hooks/useCategories';
import { Check, Hand, Settings } from 'lucide-react';
import type { Category } from '../../types';

interface AnswerProps {
  /** Focus the first category: the user got here by keyboard. */
  focusFirst: boolean;
  onSave: (categoryId: number, comment?: string) => Promise<void>;
  onSkip: () => void;
  onOpenSettings: () => void;
}

interface IdlePromptProps extends AnswerProps {
  startedAt: number;
  durationSeconds: number;
  /** Absences queued behind this one. */
  waiting: number;
  /** This absence replaced an answered one in the open window. */
  advanced: boolean;
}

/** "14:05", with the date when it is not today. */
function formatSince(startedAt: number): string {
  const date = new Date(startedAt * 1000);
  const time = date.toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' });
  if (date.toDateString() === new Date().toDateString()) return time;
  return `${date.toLocaleDateString('en-GB', { day: 'numeric', month: 'short' })} ${time}`;
}

/** The pick, comment and buttons of one absence. Keyed by the absence, so the next one starts clean. */
const Answer: React.FC<AnswerProps> = ({ focusFirst, onSave, onSkip, onOpenSettings }) => {
  const { data: categories, isError, refetch } = usePinnedCategories();
  const [selectedId, setSelectedId] = useState<number | null>(null);
  const [comment, setComment] = useState('');
  const [isSaving, setIsSaving] = useState(false);
  const [saveFailed, setSaveFailed] = useState(false);
  const gridRef = useRef<HTMLDivElement>(null);
  const focusPending = useRef(focusFirst);

  useEffect(() => {
    if (focusPending.current && categories?.length) {
      focusPending.current = false;
      gridRef.current?.querySelector('button')?.focus();
    }
  }, [categories]);

  // The comment field takes room from the grid; keep the picked tile in sight.
  useEffect(() => {
    gridRef.current?.querySelector('[aria-pressed="true"]')?.scrollIntoView({ block: 'nearest' });
  }, [selectedId]);

  const save = async () => {
    if (selectedId === null || isSaving) return;
    setIsSaving(true);
    setSaveFailed(false);
    try {
      await onSave(selectedId, comment || undefined);
    } catch (error) {
      console.error('Failed to save the idle activity:', error);
      setSaveFailed(true);
      setIsSaving(false);
    }
  };

  let body: React.ReactNode;
  if (categories?.length) {
    body = (
      <div className="grid grid-cols-3 gap-3">
        {categories.map((category: Category) => {
          const picked = selectedId === category.id;
          return (
            <button
              key={category.id}
              type="button"
              aria-pressed={picked}
              disabled={isSaving}
              onClick={() => setSelectedId(category.id)}
              className={`relative flex flex-col items-center justify-center p-4 rounded-xl border-2 transition-all motion-reduce:transition-none ${
                picked ? 'border-primary-500' : 'border-gray-200 dark:border-gray-700 hover:border-gray-300 dark:hover:border-gray-600'
              }`}
              style={picked ? { borderColor: category.color, backgroundColor: category.color + '20' } : undefined}
            >
              {picked && <Check className="absolute top-1 right-1 w-4 h-4 text-gray-900 dark:text-white" aria-hidden="true" />}
              <span className="text-2xl mb-1" aria-hidden="true">{category.icon}</span>
              <span title={category.name} className="w-full text-center text-xs font-medium break-words line-clamp-2 text-gray-700 dark:text-gray-300">
                {category.name}
              </span>
            </button>
          );
        })}
      </div>
    );
  } else if (categories) {
    body = (
      <div className="text-center text-sm text-gray-600 dark:text-gray-400">
        <p className="font-medium">No pinned categories.</p>
        <p className="mt-1">Pin some in Settings → Categories to pick them here.</p>
      </div>
    );
  } else if (isError) {
    body = (
      <div className="text-center text-sm text-gray-600 dark:text-gray-400">
        <p className="mb-3">Couldn't load categories.</p>
        <Button variant="secondary" onClick={() => refetch()}>Retry</Button>
      </div>
    );
  } else {
    body = (
      <div className="grid grid-cols-3 gap-3" aria-busy="true" aria-label="Loading categories">
        {[0, 1, 2].map((i) => (
          <div key={i} className="h-[92px] rounded-xl bg-gray-100 dark:bg-gray-700 animate-pulse motion-reduce:animate-none" />
        ))}
      </div>
    );
  }

  return (
    <>
      <div ref={gridRef} role="group" aria-labelledby="idle-question" className="flex-1 min-h-0 overflow-y-auto p-1 -mx-1 mb-5">
        {body}
      </div>

      {selectedId !== null && (
        <div className="mb-5 animate-fade-in motion-reduce:animate-none">
          <label htmlFor="idle-comment" className="block text-sm font-medium text-gray-700 dark:text-gray-300 mb-2">
            Comment (optional)
          </label>
          <input
            id="idle-comment"
            type="text"
            value={comment}
            readOnly={isSaving}
            onChange={(e) => setComment(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter' && !e.repeat && !e.nativeEvent.isComposing) save();
            }}
            placeholder="What were you thinking about, who did you call..."
            className="w-full px-4 py-2 border border-gray-300 dark:border-gray-600 rounded-lg
                       bg-white dark:bg-gray-700 text-gray-900 dark:text-white
                       focus:ring-2 focus:ring-primary-500 focus:border-transparent
                       placeholder-gray-400 dark:placeholder-gray-500"
          />
        </div>
      )}

      {saveFailed && (
        <p role="alert" className="mb-3 text-center text-sm text-red-600 dark:text-red-400">
          Couldn't save. Try again.
        </p>
      )}

      <div className="flex gap-3">
        <Button variant="secondary" className="flex-1 motion-reduce:transform-none" onClick={onSkip} disabled={isSaving}>
          Skip
        </Button>
        <Button variant="primary" className="flex-1 motion-reduce:transform-none" onClick={save} disabled={selectedId === null || isSaving}>
          {isSaving ? 'Saving…' : 'Save'}
        </Button>
      </div>

      <div className="mt-5 pt-4 border-t border-gray-200 dark:border-gray-700">
        <button
          type="button"
          onClick={onOpenSettings}
          disabled={isSaving}
          className="w-full flex items-center justify-center gap-2 px-4 py-2.5 rounded-lg
                     text-sm font-medium text-gray-600 dark:text-gray-400
                     hover:text-primary-600 dark:hover:text-primary-400
                     hover:bg-gray-50 dark:hover:bg-gray-700/50
                     transition-all duration-200 motion-reduce:transition-none group"
        >
          <Settings className="w-4 h-4 transition-transform group-hover:rotate-90 motion-reduce:transform-none" aria-hidden="true" />
          <span className="text-center">
            Change when this popup appears
            <span className="block text-xs text-gray-500 dark:text-gray-400 mt-0.5">
              (Idle Prompt Threshold in Settings)
            </span>
          </span>
        </button>
      </div>
    </>
  );
};

/** The whole idle prompt window: only the category grid scrolls. */
const IdlePrompt: React.FC<IdlePromptProps> = ({ startedAt, durationSeconds, waiting, advanced, ...answer }) => (
  <div
    role="dialog"
    aria-labelledby="idle-title"
    aria-describedby="idle-away"
    className="h-screen flex flex-col p-6 bg-white dark:bg-gray-800"
  >
    <div className="text-center mb-6">
      <Hand className="w-10 h-10 mx-auto mb-2 text-primary-600 dark:text-primary-400" aria-hidden="true" />
      <h1 id="idle-title" className="text-xl font-semibold text-gray-900 dark:text-white">
        You're back!
      </h1>
      <div aria-live="polite" className="text-gray-600 dark:text-gray-400 mt-1">
        <p id="idle-away">
          Away for: <span title={formatDuration(durationSeconds)} className="font-medium tabular-nums text-primary-700 dark:text-primary-300">{formatDurationCompact(durationSeconds)}</span>
        </p>
        {(waiting > 0 || advanced) && (
          <p className="text-sm tabular-nums">
            since {formatSince(startedAt)}
            {waiting > 0 && ` · ${waiting} more waiting`}
          </p>
        )}
      </div>
    </div>

    <p id="idle-question" className="text-sm font-medium text-gray-700 dark:text-gray-300 mb-3 text-center">
      What were you doing?
    </p>
    <Answer key={startedAt} {...answer} />
  </div>
);

export default IdlePrompt;
