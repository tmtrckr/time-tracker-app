export interface InputProps extends React.InputHTMLAttributes<HTMLInputElement> {
  label?: string;
  help?: string;
  multiline?: boolean;
  /** monospace, used for registry URLs and rule patterns */
  mono?: boolean;
  rows?: number;
}
