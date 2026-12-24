import React, { useState } from 'react';
import { ScrollText } from 'lucide-react';
import { useTranscriptCounts, useTranscripts } from '../../hooks/useCapture';
import { useStore } from '../../store';
import { isTauriAvailable } from '../../utils/tauri';
import Button from '../Common/Button';
import { SkeletonLoader } from '../Common/SkeletonLoader';
import { LoadError } from '../Settings/SettingsCard';
import { SegmentList } from '../Transcripts/SegmentList';

const Lines: React.FC<{ startMs: number; endMs: number; activityId: number }> = ({ startMs, endMs, activityId }) => {
  const { data, error, refetch } = useTranscripts(startMs, endMs, activityId);
  if (error) return <LoadError what="the transcript" error={error} onRetry={() => refetch()} />;
  if (!data) return <SkeletonLoader lines={3} />;
  return <SegmentList segments={data} />;
};

const Transcript: React.FC<{ activityId: number }> = ({ activityId }) => {
  const [open, setOpen] = useState(false);
  const { start, end } = useStore.getState().getDateRange();
  const startMs = start.getTime();
  // The backend's end is exclusive; the range ends on the last millisecond of a day.
  const endMs = end.getTime() + 1;
  const { data: counts } = useTranscriptCounts(startMs, endMs);
  const count = counts?.[activityId];
  if (!count) return null;

  return (
    <>
      <Button
        type="button"
        variant="secondary"
        size="sm"
        aria-expanded={open}
        onClick={(e) => {
          e.stopPropagation();
          setOpen(!open);
        }}
      >
        <ScrollText className="w-4 h-4 mr-1" />
        Transcript ({count})
      </Button>
      {open && (
        <div className="basis-full order-last mt-2 cursor-auto" onClick={(e) => e.stopPropagation()}>
          <Lines startMs={startMs} endMs={endMs} activityId={activityId} />
        </div>
      )}
    </>
  );
};

/** "Transcript (n)" in an expanded History row, for activities during which something was said. */
export const ActivityTranscript: React.FC<{ activityId: number }> = ({ activityId }) =>
  isTauriAvailable() && activityId > 0 ? <Transcript activityId={activityId} /> : null;
