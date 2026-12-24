export interface ProgressRowProps {
  rank: number;
  name: string;
  badge?: React.ReactNode;
  value: string;
  percent: string;
  /** bar width 0-100, relative to the largest row */
  fill: number;
  color?: string;
}
