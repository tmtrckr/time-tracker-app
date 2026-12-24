import React, { useMemo, useState } from 'react';
import { addDays, format, isValid, parse, startOfDay } from 'date-fns';
import { ScrollText, Trash2 } from 'lucide-react';
import { useDeleteAllTranscripts, useDeleteSession, useTranscripts } from '../../hooks/useCapture';
import type { Segment } from '../../services/api/capture';
import { TAURI_REQUIRED_ERROR } from '../../services/api/utils';
import { useStore } from '../../store';
import { formatTime } from '../../utils/format';
import { isTauriAvailable } from '../../utils/tauri';
import { showSuccess } from '../../utils/toast';
import Button from '../Common/Button';
import Card from '../Common/Card';
import { ConfirmDialog } from '../Common/Modal';
import { SkeletonCard } from '../Common/SkeletonLoader';
import { LoadError, Warning } from '../Settings/SettingsCard';
import { SegmentList } from './SegmentList';

/** Sessions in order of their first line of the day. */
function bySession(segments: Segment[]): [number, Segment[]][] {
  const sessions = new Map<number, Segment[]>();
  for (const segment of segments) {
    const session = sessions.get(segment.session_id);
    if (session) session.push(segment);
    else sessions.set(segment.session_id, [segment]);
  }
  return [...sessions];
}

const Day: React.FC<{ day: Date }> = ({ day }) => {
  const { data: segments, error, refetch } = useTranscripts(day.getTime(), addDays(day, 1).getTime());
  const deleteSession = useDeleteSession();
  const timeFormat = useStore((state) => state.settings.time_format);
  const [deleting, setDeleting] = useState<number | null>(null);
  const sessions = useMemo(() => bySession(segments ?? []), [segments]);

  if (error) return <LoadError what="transcripts" error={error} onRetry={() => refetch()} />;
  if (!segments) {
    return (
      <div className="space-y-4">
        <SkeletonCard />
        <SkeletonCard />
      </div>
    );
  }
  if (sessions.length === 0) {
    return (
      <div className="text-center py-12 px-4">
        <ScrollText className="w-16 h-16 mx-auto mb-4 text-gray-400 dark:text-gray-500" />
        <p className="text-gray-600 dark:text-gray-400">No transcripts for this day</p>
      </div>
    );
  }

  return (
    <div className="space-y-4">
      {sessions.map(([id, lines]) => (
        <Card key={id}>
          <div className="flex items-center justify-between gap-3 mb-4">
            <h3 className="text-base font-semibold text-gray-900 dark:text-white tabular-nums">
              {formatTime(lines[0].started_at_ms, timeFormat)} – {formatTime(lines[lines.length - 1].ended_at_ms, timeFormat)}
            </h3>
            <Button type="button" variant="secondary" size="sm" onClick={() => setDeleting(id)}>
              <Trash2 className="w-4 h-4 mr-1" />
              Delete
            </Button>
          </div>
          <SegmentList segments={lines} />
        </Card>
      ))}
      {deleting !== null && (
        <ConfirmDialog
          title="Delete This Session?"
          confirmLabel="Delete"
          onConfirm={() => deleteSession.mutate(deleting, { onSuccess: () => showSuccess('Session deleted successfully') })}
          onClose={() => setDeleting(null)}
        >
          <p>The whole session is deleted, including any lines from another day. This cannot be undone.</p>
        </ConfirmDialog>
      )}
    </div>
  );
};

const Transcripts: React.FC = () => {
  const [date, setDate] = useState(() => format(new Date(), 'yyyy-MM-dd'));
  const [askDelete, setAskDelete] = useState(false);
  const deleteAll = useDeleteAllTranscripts();
  const day = useMemo(() => startOfDay(parse(date, 'yyyy-MM-dd', new Date())), [date]);
  const available = isTauriAvailable();

  return (
    <div className="space-y-6">
      <div className="flex items-end justify-between gap-4 flex-wrap">
        <div>
          <h2 className="text-2xl font-bold text-gray-900 dark:text-white">Transcripts</h2>
          <p className="text-sm text-gray-500 dark:text-gray-400 mt-1">What was said, by you ("me") and by others ("them")</p>
        </div>
        <div className="flex items-center gap-2">
          <input
            type="date"
            aria-label="Day"
            value={date}
            onChange={(e) => setDate(e.target.value)}
            className="px-3 py-1.5 text-sm border border-gray-300 dark:border-gray-600 rounded-lg bg-white dark:bg-gray-700 text-gray-900 dark:text-white dark:[color-scheme:dark]"
          />
          <Button type="button" variant="secondary" size="sm" disabled={!available || deleteAll.isPending} onClick={() => setAskDelete(true)}>
            Delete All
          </Button>
        </div>
      </div>

      {!available ? <Warning>{TAURI_REQUIRED_ERROR}</Warning> : isValid(day) && <Day day={day} />}

      {askDelete && (
        <ConfirmDialog
          title="Delete All Transcripts?"
          confirmLabel="Delete All"
          onConfirm={() => deleteAll.mutate(undefined, { onSuccess: () => showSuccess('All transcripts deleted') })}
          onClose={() => setAskDelete(false)}
        >
          <p>Every transcript of every day is deleted. This cannot be undone.</p>
        </ConfirmDialog>
      )}
    </div>
  );
};

export default Transcripts;
