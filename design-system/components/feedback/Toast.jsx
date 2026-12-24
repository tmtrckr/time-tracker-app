import React from 'react';

import { Icon } from '../core/Icon';
const ICONS = { success: 'Check', error: 'X', info: 'Info' };
export function Toast({ type = 'success', children }) {
  return (
    <div className={`tt-toast tt-toast--${type}`} role="status">
      <span className="tt-toast__icon"><Icon name={ICONS[type]} size={14} strokeWidth={3} /></span>{children}
    </div>
  );
}
