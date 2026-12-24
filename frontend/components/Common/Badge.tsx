import React from 'react';

const TONES = {
  neutral: 'bg-gray-100 dark:bg-gray-700 text-gray-700 dark:text-gray-300',
  info: 'bg-primary-100 dark:bg-blue-900/30 text-primary-700 dark:text-primary-400',
  success: 'bg-green-100 dark:bg-green-900/30 text-green-800 dark:text-green-400',
  warning: 'bg-yellow-100 dark:bg-yellow-900/30 text-yellow-700 dark:text-yellow-400',
  error: 'bg-red-100 dark:bg-red-900/30 text-red-800 dark:text-red-400',
};

export type BadgeTone = keyof typeof TONES;

const Badge: React.FC<{ tone?: BadgeTone; children: React.ReactNode }> = ({ tone = 'neutral', children }) => (
  <span className={`inline-flex items-center px-2 py-0.5 rounded text-xs whitespace-nowrap ${TONES[tone]}`}>{children}</span>
);

export default Badge;
