import React from 'react';

export function NavItem({ icon, label, active, variant = 'main', onClick }) {
  return (
    <button type="button" className={`tt-nav tt-nav--${variant}`} aria-current={active ? 'page' : undefined} onClick={onClick}>
      {icon}<span>{label}</span>
    </button>
  );
}
