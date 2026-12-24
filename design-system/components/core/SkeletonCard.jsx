import React from 'react';

import { SkeletonLoader } from './SkeletonLoader';
export function SkeletonCard() {
  return (
    <div className="tt-card tt-card--md">
      <div style={{ marginBottom: 16 }}><SkeletonLoader height={24} width="33%" /></div>
      <SkeletonLoader lines={3} />
    </div>
  );
}
