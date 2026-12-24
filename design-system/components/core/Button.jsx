import React from 'react';

export function Button({ variant = 'primary', size = 'md', className = '', children, ...props }) {
  return <button type="button" className={`tt-btn tt-btn--${variant} tt-btn--${size} ${className}`} {...props}>{children}</button>;
}
