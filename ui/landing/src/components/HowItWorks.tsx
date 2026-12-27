import React from 'react';
import './HowItWorks.css';
import SectionHead from './SectionHead';

const STEPS = [
  {
    step: '01',
    title: 'Add your domain',
    description:
      'Enter a domain like go.yourbrand.com and add the DNS records we show you. We take care of the certificate.',
    preview: 'go.yourbrand.com · HTTPS ready',
  },
  {
    step: '02',
    title: 'Create a link',
    description:
      'Paste your destination, choose a short name, and add routing rules or a QR code if you need them.',
    preview: '/spring-sale · rules & QR',
  },
  {
    step: '03',
    title: 'See results',
    description:
      'Share the link and watch clicks arrive. With Pro or Agency, follow them through to conversions and revenue.',
    preview: 'clicks · conversions · revenue',
  },
];

const HowItWorks: React.FC = () => {
  return (
    <section id="how-it-works" className="how-it-works section">
      <div className="container">
        <SectionHead eyebrow="How it works" title="From domain to first click in three steps">
          Nothing to install. You do everything in the dashboard.
        </SectionHead>

        <ol className="steps">
          {STEPS.map((step) => (
            <li key={step.step} className="step">
              <div className="step-head">
                <span className="step-number" aria-hidden="true">{step.step}</span>
                <span className="step-preview">{step.preview}</span>
              </div>
              <h3>{step.title}</h3>
              <p>{step.description}</p>
            </li>
          ))}
        </ol>
      </div>
    </section>
  );
};

export default HowItWorks;
