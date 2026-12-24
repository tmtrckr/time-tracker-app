export interface ButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  /** thinking/paused are the header's active-state buttons */
  variant?: 'primary' | 'secondary' | 'ghost' | 'danger' | 'success' | 'thinking' | 'paused';
  size?: 'sm' | 'md' | 'lg';
  children: React.ReactNode;
}
