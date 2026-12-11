import React from 'react';
import './Hero.css';
import { ArrowRightIcon, BarChartIcon, LinkIcon, QrCodeIcon, UsersIcon } from './Icons';
import { getDashboardUrl } from '../config/runtimeEnv';

// Made-up figures for the illustration, which is labelled "Example". The link
// with the most clicks earns the least: that is the point of the product.
const EXAMPLE_LINKS = [
  { link: '/newsletter', clicks: '1,240', conversions: '62', revenue: '€3,038' },
  { link: '/partners', clicks: '860', conversions: '31', revenue: '€1,519' },
  { link: '/instagram', clicks: '4,910', conversions: '9', revenue: '€441' },
];

const Hero: React.FC = () => {
  return (
    <section className="hero" id="top">
      <div className="hero-glow" aria-hidden="true" />
      <div className="container">
        <div className="hero-content">
          <div className="hero-text">
            <div className="hero-badge">
              <BarChartIcon width={14} height={14} />
              For marketing teams and agencies
            </div>
            <h1 className="hero-title">
              Know which links
              <span className="gradient-text"> bring in sales</span>
            </h1>
            <p className="hero-subtitle">
              Put your campaigns on short links with your own domain, then see the clicks,
              conversions and revenue behind each one.
            </p>
            <div className="hero-actions">
              <a href={getDashboardUrl()} className="btn btn-primary btn-large">
                Start free
                <ArrowRightIcon width={18} height={18} />
              </a>
              <a href="#pricing" className="btn btn-secondary btn-large">
                See pricing
              </a>
            </div>
            <p className="hero-note">Free to start, no credit card. Conversion tracking is included in Pro.</p>
            <div className="hero-highlights">
              <div className="highlight">
                <LinkIcon width={18} height={18} />
                <span>Your own domains</span>
              </div>
              <div className="highlight">
                <QrCodeIcon width={18} height={18} />
                <span>Branded QR codes</span>
              </div>
              <div className="highlight">
                <UsersIcon width={18} height={18} />
                <span>Team workspaces</span>
              </div>
            </div>
          </div>
          <div className="hero-visual">
            <figure className="hero-report" aria-label="Example report of three links">
              <figcaption className="hero-report-header">
                <span className="hero-report-title">Spring sale</span>
                <span className="example-label">Example</span>
              </figcaption>
              <ul className="hero-report-links">
                {EXAMPLE_LINKS.map((row) => (
                  <li key={row.link} className="hero-report-link">
                    <p className="hero-report-url">
                      <span className="hero-report-domain">go.yourbrand.com</span>{row.link}
                    </p>
                    <dl className="hero-report-figures">
                      <div>
                        <dt>Clicks</dt>
                        <dd>{row.clicks}</dd>
                      </div>
                      <div>
                        <dt>Conversions</dt>
                        <dd>{row.conversions}</dd>
                      </div>
                      <div className="hero-report-revenue">
                        <dt>Revenue</dt>
                        <dd>{row.revenue}</dd>
                      </div>
                    </dl>
                  </li>
                ))}
              </ul>
              <p className="hero-report-insight">The most clicked link earned the least.</p>
            </figure>
          </div>
        </div>
      </div>
    </section>
  );
};

export default Hero;
