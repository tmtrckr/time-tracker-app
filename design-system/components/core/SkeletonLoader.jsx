import React from 'react';

export function SkeletonLoader({ lines = 1, height = 16, width }) {
  return (
    <div className="tt-pulse" style={{ width }}>
      {Array.from({ length: lines }, (_, i) => <div key={i} className="tt-skel" style={{ height, width: i === lines - 1 ? '75%' : '100%' }} />)}
    </div>
  );
}
