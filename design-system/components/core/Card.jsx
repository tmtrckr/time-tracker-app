import React from 'react';

export function Card({ padding = 'md', className = '', style, children }) {
  return <div className={`tt-card ${padding === 'none' ? '' : `tt-card--${padding}`} ${className}`} style={style}>{children}</div>;
}
