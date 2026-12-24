import React from 'react';

export function ProgressRow({ rank, name, badge, value, title, percent, fill, color = 'var(--primary-500)' }) {
  return (
    <div>
      <div className="tt-prog__head">
        <span className="tt-prog__rank">{rank}</span><span className="tt-prog__name">{name}</span>{badge}
        <span className="tt-prog__value" title={title}>{value}<small>{percent}</small></span>
      </div>
      <div className="tt-prog__track"><div className="tt-prog__fill" style={{ width: `${fill}%`, background: color }} /></div>
    </div>
  );
}
