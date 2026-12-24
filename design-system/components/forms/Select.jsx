import React from 'react';

export function Select({ label, help, options, ...props }) {
  return (
    <label className="tt-field">
      {label && <span className="tt-field__label">{label}</span>}
      <select className="tt-field__control" {...props}>{options.map((o) => <option key={o.value} value={o.value}>{o.label}</option>)}</select>
      {help && <p className="tt-field__help">{help}</p>}
    </label>
  );
}
