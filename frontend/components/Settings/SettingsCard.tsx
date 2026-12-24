import React from 'react';
import { AlertCircle } from 'lucide-react';
import Button from '../Common/Button';

/** The titled card every Settings tab stacks. */
export const SettingsCard: React.FC<{ title: string; aside?: React.ReactNode; children: React.ReactNode }> = ({
  title,
  aside,
  children,
}) => (
  <section className="bg-white dark:bg-gray-800 rounded-xl p-4 sm:p-6 shadow-sm">
    <div className="flex items-center justify-between gap-3 mb-4">
      <h3 className="text-lg font-semibold text-gray-900 dark:text-white">{title}</h3>
      {aside}
    </div>
    <div className="space-y-4">{children}</div>
  </section>
);

export const Warning: React.FC<{ children: React.ReactNode }> = ({ children }) => (
  <div
    role="alert"
    className="flex items-start gap-2 p-3 rounded-lg border text-sm bg-yellow-50 dark:bg-yellow-900/30 border-yellow-200 dark:border-yellow-800 text-gray-700 dark:text-gray-300"
  >
    <AlertCircle className="w-4 h-4 mt-0.5 flex-shrink-0 text-yellow-700 dark:text-yellow-400" />
    <div className="min-w-0 flex-1">{children}</div>
  </div>
);

export const LoadError: React.FC<{ what: string; error: unknown; onRetry: () => void }> = ({ what, error, onRetry }) => (
  <Warning>
    <p className="break-words">
      Failed to load {what}: {error instanceof Error ? error.message : String(error)}
    </p>
    <Button type="button" variant="secondary" size="sm" className="mt-2" onClick={onRetry}>
      Retry
    </Button>
  </Warning>
);

export const fieldClass =
  'w-full px-4 py-2 border border-gray-300 dark:border-gray-600 rounded-lg bg-white dark:bg-gray-700 text-gray-900 dark:text-white';
export const labelClass = 'block text-sm font-medium text-gray-700 dark:text-gray-300 mb-2';
export const helpClass = 'text-sm text-gray-600 dark:text-gray-400 mt-1';
