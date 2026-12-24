export interface ProgressRowProps {
  rank: number;
  name: string;
  badge?: React.ReactNode;
  value: string;
  /** full `Nh Um Ps`, shown on hover when `value` is compact */
  title?: string;
  percent: string;
  /** bar width 0-100, relative to the largest row */
  fill: number;
  color?: string;
}
