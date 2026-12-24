import React from 'react';

export function Badge({ tone = 'neutral', color, pill, children }) {
  const style = color ? { background: `${color}20`, color } : undefined;
  return <span className={`tt-badge ${color ? '' : `tt-badge--${tone}`} ${pill ? 'tt-badge--pill' : ''}`} style={style}>{children}</span>;
}
