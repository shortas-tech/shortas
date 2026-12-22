import React from 'react';
import './ClosingCta.css';
import { ArrowRightIcon } from './Icons';
import { getDashboardUrl, getSalesEmail } from '../config/runtimeEnv';

const ClosingCta: React.FC = () => {
  return (
    <section className="closing section">
      <div className="container">
        <div className="closing-card">
          <div className="closing-inner">
            <h2 className="closing-title">See what your next campaign really brings in</h2>
            <p className="closing-subtitle">
              Start with 50 links and your own domain for free. Upgrade when you want to track sales.
            </p>
            <div className="closing-actions">
              <a href={getDashboardUrl()} className="btn btn-brand btn-large">
                Start free
                <ArrowRightIcon width={18} height={18} />
              </a>
              <a href={`mailto:${getSalesEmail()}`} className="btn btn-secondary btn-large">
                Contact sales
              </a>
            </div>
          </div>
        </div>
      </div>
    </section>
  );
};

export default ClosingCta;
