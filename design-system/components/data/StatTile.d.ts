export interface StatTileProps {
  icon: string;
  label: string;
  value: string;
  /** full `Nh Um Ps`, shown on hover when `value` is compact */
  title?: string;
  tone?: 'primary' | 'green' | 'yellow' | 'red';
}
