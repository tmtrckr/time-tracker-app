import React from 'react';

export function Tabs({ tabs, value, onChange }) {
  return (
    <div className="tt-tabs" role="tablist">
      {tabs.map((t) => <button type="button" role="tab" key={t.value} aria-selected={t.value === value} onClick={() => onChange(t.value)}>{t.label}</button>)}
    </div>
  );
}
