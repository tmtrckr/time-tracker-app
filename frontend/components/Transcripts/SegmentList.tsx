import React from 'react';
import type { Segment } from '../../services/api/capture';
import { useStore } from '../../store';
import { formatTime } from '../../utils/format';
import Badge from '../Common/Badge';

/** Transcript lines. Speech is third-party text: it is only ever rendered as text. */
export const SegmentList: React.FC<{ segments: Segment[] }> = ({ segments }) => {
  const timeFormat = useStore((state) => state.settings.time_format);
  return (
    <ul className="space-y-3">
      {segments.map((segment) => (
        <li key={segment.id} className="flex items-start gap-3">
          <span className={`${timeFormat === '12h' ? 'w-20' : 'w-16'} flex-shrink-0 text-xs leading-5 tabular-nums text-gray-600 dark:text-gray-400 whitespace-nowrap`}>
            {formatTime(segment.started_at_ms, timeFormat)}
          </span>
          <span className="w-12 flex-shrink-0">
            <Badge tone={segment.source === 'mic' ? 'info' : 'neutral'}>{segment.source === 'mic' ? 'me' : 'them'}</Badge>
          </span>
          <span className="min-w-0 flex-1 text-sm leading-5 text-gray-900 dark:text-gray-100 whitespace-pre-wrap break-words">
            {segment.text}
          </span>
        </li>
      ))}
    </ul>
  );
};
