import React from 'react';

export function SegmentedControl({ options, value, onChange }) {
  return (
    <div className="tt-seg">
      {options.map((o) => <button type="button" key={o.value} aria-pressed={o.value === value} onClick={() => onChange(o.value)}>{o.label}</button>)}
    </div>
  );
}
