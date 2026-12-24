import React from 'react';
import { Activity, ManualEntry } from '../../types';
import { formatDuration, formatDurationCompact, formatTime } from '../../utils/format';
import Button from '../Common/Button';
import { ActivityTranscript } from './ActivityTranscript';
import { Edit2, Trash2, Play, Tag } from 'lucide-react';

export type HistoryItem = {
  id: string;
  type: 'activity' | 'manual';
  data: Activity | ManualEntry;
  startTime: Date;
  endTime: Date;
  duration: number;
};

type CategoryInfo = { name: string; color: string; icon: string };

interface HistoryItemProps {
  item: HistoryItem;
  isSelected: boolean;
  onSelect: (id: string) => void;
  getCategoryInfo: (categoryId?: number) => CategoryInfo;
  isActivityInProgress?: Set<number>;
  onEdit?: (entry: ManualEntry) => void;
  onDeleteActivity?: (id: number) => void;
  onDeleteManualEntry?: (id: number) => void;
  onCreateRule?: (activity: Activity) => void;
  isDeletingActivity?: boolean;
  isDeletingManualEntry?: boolean;
}

interface HistoryRowProps {
  item: HistoryItem;
  isSelected: boolean;
  onSelect: (id: string) => void;
  category: CategoryInfo;
  title: string;
  badges?: React.ReactNode;
  subtitle?: string;
  /** A running item still ticks in seconds. */
  running?: boolean;
  /** The action strip of the expanded row. */
  children: React.ReactNode;
}

/** A clickable card: the header is the disclosure button, the actions sit beside it, not inside it. */
const HistoryRow: React.FC<HistoryRowProps> = ({
  item,
  isSelected,
  onSelect,
  category,
  title,
  badges,
  subtitle,
  running = false,
  children,
}) => (
  <div
    className={`
      rounded-xl border transition-colors duration-150
      ${isSelected
        ? 'border-primary-500 dark:border-primary-500 bg-primary-50 dark:bg-primary-900/20'
        : 'bg-white dark:bg-gray-800 border-gray-200 dark:border-gray-700 hover:border-gray-300 dark:hover:border-gray-600'
      }
    `}
  >
    <button
      type="button"
      aria-expanded={isSelected}
      onClick={() => onSelect(isSelected ? '' : item.id)}
      className="flex w-full items-start gap-2 sm:gap-3 p-4 rounded-xl text-left"
    >
      <span
        className="w-8 h-8 sm:w-10 sm:h-10 rounded-lg flex items-center justify-center text-base sm:text-lg flex-shrink-0"
        style={{ backgroundColor: category.color + '20' }}
      >
        {category.icon}
      </span>

      <span className="block flex-1 min-w-0">
        <span className="flex items-center justify-between gap-2 flex-wrap">
          <span className="flex items-center gap-1.5 sm:gap-2 flex-wrap min-w-0">
            <span className="font-medium text-gray-900 dark:text-white truncate text-sm sm:text-base">{title}</span>
            {badges}
          </span>
          <span
            title={formatDuration(item.duration)}
            className="text-base sm:text-lg font-semibold tabular-nums text-gray-900 dark:text-white whitespace-nowrap flex-shrink-0"
          >
            {running ? formatDuration(item.duration) : formatDurationCompact(item.duration)}
          </span>
        </span>

        {subtitle && (
          <span className="block text-xs sm:text-sm text-gray-600 dark:text-gray-400 truncate mt-1">{subtitle}</span>
        )}

        <span className="flex items-center gap-2 sm:gap-3 md:gap-4 mt-2 text-xs text-gray-600 dark:text-gray-400 flex-wrap">
          <span className="whitespace-nowrap tabular-nums">
            {formatTime(item.startTime.getTime())} - {formatTime(item.endTime.getTime())}
          </span>
          <span
            className="px-1.5 sm:px-2 py-0.5 rounded whitespace-nowrap flex-shrink-0"
            style={{ backgroundColor: category.color + '20', color: category.color }}
          >
            {category.name}
          </span>
        </span>
      </span>
    </button>

    {isSelected && (
      <div className="mx-4 pb-4 pt-3 sm:pt-4 border-t border-gray-200 dark:border-gray-700 flex gap-2 flex-wrap">
        {children}
      </div>
    )}
  </div>
);

export const ActivityItem: React.FC<HistoryItemProps & { item: HistoryItem & { data: Activity } }> = ({
  item,
  isSelected,
  onSelect,
  getCategoryInfo,
  isActivityInProgress = new Set(),
  onCreateRule,
  onDeleteActivity,
  isDeletingActivity = false,
}) => {
  const activity = item.data;
  const running = isActivityInProgress.has(activity.id!);

  return (
    <HistoryRow
      item={item}
      isSelected={isSelected}
      onSelect={onSelect}
      category={getCategoryInfo(activity.category_id ?? undefined)}
      title={activity.app_name}
      subtitle={activity.window_title ?? undefined}
      running={running}
      badges={
        <>
          {activity.is_idle && (
            <span className="px-1.5 sm:px-2 py-0.5 text-xs rounded bg-yellow-100 text-yellow-700 dark:bg-yellow-900/30 dark:text-yellow-400 whitespace-nowrap flex-shrink-0">
              Idle
            </span>
          )}
          {running && (
            <span className="px-1.5 sm:px-2 py-0.5 text-xs rounded bg-blue-100 text-blue-700 dark:bg-blue-900/30 dark:text-blue-400 whitespace-nowrap flex-shrink-0 flex items-center gap-1">
              <Play className="w-3 h-3" />
              Active
            </span>
          )}
        </>
      }
    >
      {onCreateRule && (
        <Button type="button" variant="primary" size="sm" onClick={() => onCreateRule(activity)}>
          <Tag className="w-4 h-4 mr-1" />
          Create New Rule
        </Button>
      )}
      <ActivityTranscript activityId={activity.id!} />
      {onDeleteActivity && (
        <Button
          type="button"
          variant="secondary"
          size="sm"
          onClick={() => onDeleteActivity(activity.id!)}
          disabled={isDeletingActivity || !activity.id}
        >
          {isDeletingActivity ? (
            'Deleting...'
          ) : (
            <>
              <Trash2 className="w-4 h-4 mr-1" />
              Delete
            </>
          )}
        </Button>
      )}
    </HistoryRow>
  );
};

export const ManualItem: React.FC<HistoryItemProps & { item: HistoryItem & { data: ManualEntry } }> = ({
  item,
  isSelected,
  onSelect,
  getCategoryInfo,
  onEdit,
  onDeleteManualEntry,
  isDeletingManualEntry = false,
}) => {
  const entry = item.data;

  return (
    <HistoryRow
      item={item}
      isSelected={isSelected}
      onSelect={onSelect}
      category={getCategoryInfo(entry.category_id ?? undefined)}
      title={entry.description || 'Manual Entry'}
    >
      {onEdit && (
        <Button type="button" variant="primary" size="sm" onClick={() => onEdit(entry)}>
          <Edit2 className="w-4 h-4 mr-1" />
          Edit
        </Button>
      )}
      {onDeleteManualEntry && (
        <Button
          type="button"
          variant="secondary"
          size="sm"
          onClick={() => onDeleteManualEntry(entry.id)}
          disabled={isDeletingManualEntry}
        >
          {isDeletingManualEntry ? (
            'Deleting...'
          ) : (
            <>
              <Trash2 className="w-4 h-4 mr-1" />
              Delete
            </>
          )}
        </Button>
      )}
    </HistoryRow>
  );
};
