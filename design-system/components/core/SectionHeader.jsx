import React from 'react';

import { Icon } from './Icon';
export function SectionHeader({ icon, title, tone = 'primary' }) {
  return (
    <div className="tt-section">
      <div className={`tt-section__tile tt-tone-${tone}`}><Icon name={icon} /></div>
      <h3 className="tt-section__title">{title}</h3>
    </div>
  );
}
