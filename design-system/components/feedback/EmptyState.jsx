import React from 'react';

export function EmptyState({ visual, children }) {
  return <div className="tt-empty">{visual && <div className="tt-empty__visual">{visual}</div>}<p>{children}</p></div>;
}
