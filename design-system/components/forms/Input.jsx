import React from 'react';

export function Input({ label, help, multiline, mono, ...props }) {
  const Control = multiline ? 'textarea' : 'input';
  return (
    <label className="tt-field">
      {label && <span className="tt-field__label">{label}</span>}
      <Control className={`tt-field__control${mono ? ' tt-field__control--mono' : ''}`} {...props} />
      {help && <p className="tt-field__help">{help}</p>}
    </label>
  );
}
