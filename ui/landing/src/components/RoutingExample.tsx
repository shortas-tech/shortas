import React, { useState } from 'react';
import Address from './Address';

const VISITORS = [
  { label: 'iPhone · US', rule: 'OS is iOS', destination: 'https://apps.apple.com/app/yourbrand' },
  { label: 'Desktop · DE', rule: 'Country is DE', destination: 'https://shop.yourbrand.com/de' },
  { label: 'A/B test (20%)', rule: 'Random % > 80', destination: 'https://yourbrand.com/pricing-b' },
  { label: 'Other visitor', rule: 'Default destination', destination: 'https://yourbrand.com/app' },
];

const RoutingExample: React.FC = () => {
  const [visitor, setVisitor] = useState(VISITORS[0]);

  return (
    <figure className="feature-example" aria-label="Conditional routing example for go.yourbrand.com/app">
      <div className="feature-example-head">
        <div className="options" role="group" aria-label="Choose a visitor">
          {VISITORS.map((option) => (
            <button
              key={option.label}
              type="button"
              className={`option${option === visitor ? ' is-active' : ''}`}
              aria-pressed={option === visitor}
              onClick={() => setVisitor(option)}
            >
              {option.label}
            </button>
          ))}
        </div>
        <span className="example-label">Example</span>
      </div>
      <p className="routing-result" aria-live="polite">
        <span className="routing-code">302</span>
        <span>{visitor.rule} →</span>
        <span className="routing-destination">
          <Address>{visitor.destination}</Address>
        </span>
      </p>
    </figure>
  );
};

export default RoutingExample;
