import React from 'react';

import { Icon } from '../core/Icon';
export function Modal({ title, onClose, inline, animation, children }) {
  return (
    <div className={`tt-modal${inline ? ' tt-modal--inline' : ''}`}>
      <div className={`tt-modal__panel${animation ? ` animate-${animation}` : ''}`} role="dialog" aria-label={title}>
        {title && (
          <div className="tt-modal__head">
            <h2 className="tt-modal__title">{title}</h2>
            {onClose && <button type="button" className="tt-modal__close" onClick={onClose} aria-label="Close"><Icon name="X" /></button>}
          </div>
        )}
        {children}
      </div>
    </div>
  );
}
