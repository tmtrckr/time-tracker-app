export interface CalloutProps {
  type?: 'info' | 'success' | 'warning';
  icon?: string;
  title: string;
  children: React.ReactNode;
}
