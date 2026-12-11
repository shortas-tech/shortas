import React from 'react';
import './HowItWorks.css';

const HowItWorks: React.FC = () => {
  const steps = [
    {
      step: '1',
      title: 'Add your domain',
      description: 'Enter a domain like go.yourbrand.com and add the DNS records we show you. We take care of the certificate.'
    },
    {
      step: '2',
      title: 'Create a link',
      description: 'Paste your destination, choose a short name, and add routing rules or a QR code if you need them.'
    },
    {
      step: '3',
      title: 'See results',
      description: 'Share the link and watch clicks arrive. With Pro, follow them through to conversions and revenue.'
    }
  ];

  return (
    <section id="how-it-works" className="how-it-works section">
      <div className="container">
        <span className="section-eyebrow">How it works</span>
        <h2 className="section-title">From domain to first click in three steps</h2>
        <p className="section-subtitle">
          Nothing to install. You do everything in the dashboard.
        </p>

        <div className="steps-container">
          {steps.map((step, index) => (
            <div key={step.step} className="step">
              <div className="step-number" aria-hidden="true">{step.step}</div>
              <div className="step-content">
                <h3 className="step-title">{step.title}</h3>
                <p className="step-description">{step.description}</p>
              </div>
              {index < steps.length - 1 && <div className="step-connector"></div>}
            </div>
          ))}
        </div>
      </div>
    </section>
  );
};

export default HowItWorks;
