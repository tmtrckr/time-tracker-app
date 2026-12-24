import React from 'react';

import { Icon } from '../core/Icon';
const ICONS = { info: 'Lightbulb', success: 'CircleCheck', warning: 'CircleAlert' };
export function Callout({ type = 'info', icon, title, children }) {
  return (
    <div className={`tt-callout tt-callout--${type}${title ? '' : ' tt-callout--plain'}`} role={type === 'warning' ? 'alert' : undefined}>
      <div className="tt-callout__icon"><Icon name={icon || ICONS[type]} size={16} /></div>
      <div className="tt-callout__body">
        {title && <p className="tt-callout__title">{title}</p>}
        <div className="tt-callout__msg">{children}</div>
      </div>
    </div>
  );
}
