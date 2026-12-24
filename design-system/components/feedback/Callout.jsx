import React from 'react';

import { Icon } from '../core/Icon';
const ICONS = { info: 'Lightbulb', success: 'CircleCheck', warning: 'CircleAlert' };
export function Callout({ type = 'info', icon, title, children }) {
  return (
    <div className={`tt-callout tt-callout--${type}`}>
      <div className="tt-callout__icon"><Icon name={icon || ICONS[type]} size={16} /></div>
      <div><p className="tt-callout__title">{title}</p><p className="tt-callout__msg">{children}</p></div>
    </div>
  );
}
