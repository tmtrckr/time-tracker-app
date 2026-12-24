import React from 'react';

import { Icon } from '../core/Icon';
export function StatTile({ icon, label, value, tone = 'primary' }) {
  return (
    <div className="tt-stat">
      <div className={`tt-stat__tile tt-tone-${tone}`}><Icon name={icon} /></div>
      <div><p className="tt-stat__label">{label}</p><p className="tt-stat__value">{value}</p></div>
    </div>
  );
}
