import React from 'react';
import type { LucideIcon } from 'lucide-react';

interface EmptyStateProps {
  icon: LucideIcon;
  action?: React.ReactNode;
  children: React.ReactNode;
}

const EmptyState: React.FC<EmptyStateProps> = ({ icon: Icon, action, children }) => (
  <div className="text-center py-12 px-4">
    <Icon className="w-12 h-12 mx-auto mb-4 text-gray-400 dark:text-gray-500" aria-hidden="true" />
    <p className="text-gray-600 dark:text-gray-400">{children}</p>
    {action && <div className="mt-4">{action}</div>}
  </div>
);

export default EmptyState;
