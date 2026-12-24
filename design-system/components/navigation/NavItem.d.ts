export interface NavItemProps {
  icon?: React.ReactNode;
  label: string;
  active?: boolean;
  /** main = app sidebar; sub = Settings sub-navigation */
  variant?: 'main' | 'sub';
  onClick?: () => void;
}
