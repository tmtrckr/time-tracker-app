export interface ModalProps {
  title: string;
  onClose?: () => void;
  /** render in flow (cards, specimens) instead of fixed overlay */
  inline?: boolean;
  children: React.ReactNode;
}
