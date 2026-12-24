import React from 'react';

export function Toggle({ checked, onChange, disabled, label, description }) {
  return (
    <div className="tt-toggle">
      <button type="button" role="switch" aria-checked={checked} aria-label={label || 'Toggle'} disabled={disabled}
        className="tt-toggle__track" onClick={() => onChange(!checked)}><span className="tt-toggle__thumb" /></button>
      {(label || description) && (
        <div>
          {label && <span className="tt-toggle__label">{label}</span>}
          {description && <p className="tt-toggle__desc">{description}</p>}
        </div>
      )}
    </div>
  );
}
