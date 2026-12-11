import React from 'react';
import './Features.css';
import {
  BarChartIcon,
  GlobeIcon,
  LinkIcon,
  QrCodeIcon,
  ShieldIcon,
} from './Icons';

const Features: React.FC = () => {
  const features = [
    {
      icon: <GlobeIcon />,
      title: 'One link, the right page',
      description: 'Send visitors to different pages by country, language, device or day, or split traffic by percentage to test two pages. The link stays the same.'
    },
    {
      icon: <LinkIcon />,
      title: 'Your own domains',
      description: 'Use links people recognize, like go.yourbrand.com. We set up and renew the HTTPS certificate for you.'
    },
    {
      icon: <QrCodeIcon />,
      title: 'QR codes in your brand',
      description: 'Pick the colors and dot style, add your logo, and download a code for print, packaging or events.'
    },
    {
      icon: <BarChartIcon />,
      title: 'Click analytics',
      description: 'See clicks within seconds, by country, device and browser, and pick links to compare.'
    },
    {
      icon: <ShieldIcon />,
      title: 'Link checks',
      description: 'Destinations are checked regularly for known threats, and unsafe links are blocked.'
    }
  ];

  return (
    <section id="features" className="features section">
      <div className="container">
        <span className="section-eyebrow">Features</span>
        <h2 className="section-title">Everything a campaign link needs</h2>
        <p className="section-subtitle">
          Included in every plan, from your first link.
        </p>

        <div className="features-grid">
          {features.map((feature) => (
            <div key={feature.title} className="feature-card">
              <div className="feature-icon" aria-hidden="true">{feature.icon}</div>
              <h3 className="feature-title">{feature.title}</h3>
              <p className="feature-description">{feature.description}</p>
            </div>
          ))}
        </div>
      </div>
    </section>
  );
};

export default Features;
