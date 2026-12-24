import React from 'react';

// Renders a Lucide icon from the UMD global (lucide@0.562.0, same version as the app's lucide-react).
export function Icon({ name, size = 20, strokeWidth = 2, className, style }) {
  const node = window.lucide.icons[name];
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={strokeWidth}
      strokeLinecap="round" strokeLinejoin="round" className={className} style={{ flexShrink: 0, ...style }} aria-hidden="true">
      {node.map(([tag, attrs], i) => React.createElement(tag, { key: i, ...attrs }))}
    </svg>
  );
}
