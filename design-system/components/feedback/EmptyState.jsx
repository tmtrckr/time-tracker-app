import React from 'react';

import { Icon } from '../core/Icon';
export function EmptyState({ icon, action, children }) {
  return (
    <div className="tt-empty">
      <Icon name={icon} size={48} className="tt-empty__icon" />
      <p>{children}</p>
      {action && <div className="tt-empty__action">{action}</div>}
    </div>
  );
}
