import React from 'react';
import './ClosingCta.css';
import { ArrowRightIcon } from './Icons';
import { getSignUpUrl, getSalesEmail } from '../config/runtimeEnv';
import { track } from '../consent/analytics';

const ClosingCta: React.FC = () => {
  return (
    <section className="closing section">
      <div className="container">
        <div className="closing-inner">
          <div>
            <h2 className="closing-title">See what your next campaign really brings in</h2>
            <p className="closing-subtitle">
              Start with 50 links and your own domain for free. Upgrade when you want to track sales.
            </p>
          </div>
          <div className="closing-actions">
            <a href={getSignUpUrl()} className="btn btn-brand btn-revenue btn-large" onClick={() => track('start_free', { place: 'closing' })}>
              Start free
              <ArrowRightIcon width={18} height={18} />
            </a>
            <a href={`mailto:${getSalesEmail()}`} className="btn btn-secondary btn-large">
              Contact sales
            </a>
          </div>
        </div>
      </div>
    </section>
  );
};

export default ClosingCta;
