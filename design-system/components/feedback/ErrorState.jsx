import React from 'react';

import { Button } from '../core/Button';
export function ErrorState({ title = 'Something went wrong', message = 'An unexpected error occurred', onRetry }) {
  return (
    <div style={{ textAlign: 'center', padding: 'var(--space-8)' }}>
      <h2 style={{ color: 'var(--red-600)', fontSize: 'var(--text-xl)', fontWeight: 600, marginBottom: 16 }}>{title}</h2>
      <p style={{ color: 'var(--text-muted)', marginBottom: 16 }}>{message}</p>
      {onRetry && <Button onClick={onRetry}>Try again</Button>}
    </div>
  );
}
