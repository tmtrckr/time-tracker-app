export interface EmptyStateProps {
  /** Lucide PascalCase name, e.g. "Inbox" */
  icon: string;
  /** one optional control, e.g. a secondary sm Button */
  action?: React.ReactNode;
  children: React.ReactNode;
}
