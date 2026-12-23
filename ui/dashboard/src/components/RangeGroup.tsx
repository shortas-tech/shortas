import React from 'react';

interface RangeGroupProps<T> {
  options: readonly { value: T; label: string }[];
  value: T;
  onChange: (value: T) => void;
  label?: string;
  disabled?: boolean;
}

/** The period buttons of a page, such as 24H, 7D, 30D and 90D. */
function RangeGroup<T extends string | number>({ options, value, onChange, label = 'Period', disabled }: RangeGroupProps<T>) {
  return (
    <div className="range-group" role="group" aria-label={label}>
      {options.map((o) => (
        <button
          key={o.value}
          type="button"
          className={`range-btn ${value === o.value ? 'active' : ''}`}
          aria-pressed={value === o.value}
          disabled={disabled}
          onClick={() => onChange(o.value)}
        >
          {o.label}
        </button>
      ))}
    </div>
  );
}

export default RangeGroup;
