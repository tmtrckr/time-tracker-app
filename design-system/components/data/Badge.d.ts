export interface BadgeProps {
  tone?: 'neutral' | 'info' | 'success' | 'warning' | 'error';
  /** category hex; renders text in the color on a 12.5% tint of it */
  color?: string;
  pill?: boolean;
  children: React.ReactNode;
}
