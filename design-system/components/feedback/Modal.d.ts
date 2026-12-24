export interface ModalProps {
  /** omit when the content brings its own header (idle prompt) */
  title?: string;
  onClose?: () => void;
  /** render in flow (cards, specimens) instead of fixed overlay */
  inline?: boolean;
  /** 150ms entrance: slide-up = Add Entry, scale-in = idle prompt; confirm dialogs have none */
  animation?: 'fade-in' | 'slide-up' | 'scale-in';
  children: React.ReactNode;
}
