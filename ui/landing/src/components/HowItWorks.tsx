import React from 'react';
import './HowItWorks.css';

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
      'Share the link and watch clicks arrive. With Pro, follow them through to conversions and revenue.',
    preview: '1,240 clicks · €3,038',
  },
];

const HowItWorks: React.FC = () => {
  return (
    <section id="how-it-works" className="how-it-works section">
      <div className="container">
        <span className="section-eyebrow">How it works</span>
        <h2 className="section-title">From domain to first click in three steps</h2>
        <p className="section-subtitle">
          Nothing to install. You do everything in the dashboard.
        </p>

        <div className="steps-container">
          {STEPS.map((step, index) => (
            <div key={step.step} className="step">
              <div className="step-card">
                <div className="step-header">
                  <div className="step-number" aria-hidden="true">
                    {step.step}
                  </div>
                  <span className="step-preview">{step.preview}</span>
                </div>
                <div className="step-content">
                  <h3 className="step-title">{step.title}</h3>
                  <p className="step-description">{step.description}</p>
                </div>
              </div>
              {index < STEPS.length - 1 && <div className="step-connector" aria-hidden="true" />}
            </div>
          ))}
        </div>
      </div>
    </section>
  );
};

export default HowItWorks;
