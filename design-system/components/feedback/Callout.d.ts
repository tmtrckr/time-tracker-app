export interface CalloutProps {
  type?: 'info' | 'success' | 'warning';
  icon?: string;
  /** omit for a one-line settings warning (14px) */
  title?: string;
  children: React.ReactNode;
}
