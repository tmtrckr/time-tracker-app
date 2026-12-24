import React from 'react';
import type { ModelStatus } from '../../services/api/capture';
import { ConfirmDialog } from '../Common/Modal';

interface ConsentDialogProps {
  retentionDays: number;
  model?: ModelStatus;
  onAccept: () => void;
  onClose: () => void;
}

export const ConsentDialog: React.FC<ConsentDialogProps> = ({ retentionDays, model, onAccept, onClose }) => (
  <ConfirmDialog
    title="Turn on transcription?"
    confirmLabel="I understand, turn on"
    cancelLabel="Not now"
    variant="primary"
    onConfirm={onAccept}
    onClose={onClose}
  >
    <p>
      TimeTracker will listen to your <strong>microphone</strong> ("me") and your computer's <strong>sound output</strong>{' '}
      ("them") and turn speech into text on this computer.
    </p>
    <p>
      Only the text is saved (and, if you turn on <strong>Save Audio</strong>, a recording of every phrase heard), on this computer,{' '}
      {retentionDays > 0 ? `for ${retentionDays} days (changeable)` : 'until you delete it (changeable)'}.
    </p>
    <p>
      Other people's speech will be recorded as text: <strong>tell them, and get their consent where the law requires it.</strong>
    </p>
    <p>A tray indicator shows when it is listening.</p>
    {model && (
      <p>
        Speech model: {model.name} — {model.licence || 'your own model'}.
      </p>
    )}
  </ConfirmDialog>
);
