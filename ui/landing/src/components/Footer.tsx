import React from 'react';
import legalPages from 'virtual:legal-pages';
import './Footer.css';
import { getSalesEmail } from '../config/runtimeEnv';
import { EXTERNAL, getGuideLink } from '../config/links';
import { openSettings, useConsent } from '../consent/consent';
import BrandMark from './BrandMark';

const Footer: React.FC = () => {
  const year = new Date().getFullYear();
  const salesEmail = getSalesEmail();
  const { enabled: asksForConsent } = useConsent();
  const guides = [
    { href: getGuideLink('conversionTracking'), label: 'Set up conversion tracking' },
    { href: getGuideLink('aiAssistants'), label: 'Connect an AI assistant' },
    { href: getGuideLink('api'), label: 'Use the API' },
  ].filter((guide) => guide.href);

  return (
    <footer className="footer">
      <div className="container">
        <div className="footer-content">
          <div className="footer-section footer-brand">
            <div className="footer-logo">
              <h3>
                <BrandMark size={26} />
                <span aria-hidden="true">
                  shortas<span className="footer-logo-dot">.</span>
                </span>
                <span className="visually-hidden">Shortas</span>
              </h3>
              <p>Short links on your own domain, with the sales behind every click.</p>
            </div>
            <h4>Contact</h4>
            <ul>
              <li><a href={`mailto:${salesEmail}`}>{salesEmail}</a></li>
            </ul>
          </div>

          <div className="footer-section">
            <h4>Product</h4>
            <ul>
              <li><a href="#conversions">Conversion tracking</a></li>
              <li><a href="#agencies">For agencies</a></li>
              <li><a href="#features">Features</a></li>
              <li><a href="#ai">AI assistants</a></li>
              <li><a href="#pricing">Pricing</a></li>
              <li><a href="#faq">FAQ</a></li>
            </ul>
          </div>

          {guides.length > 0 && (
            <div className="footer-section">
              <h4>Documentation</h4>
              <ul>
                {guides.map((guide) => (
                  <li key={guide.label}><a href={guide.href} {...EXTERNAL}>{guide.label}</a></li>
                ))}
              </ul>
            </div>
          )}

          {(legalPages.length > 0 || asksForConsent) && (
            <div className="footer-section">
              <h4>Legal</h4>
              <ul>
                {legalPages.map((page) => (
                  <li key={page.path}><a href={page.path}>{page.label}</a></li>
                ))}
                {asksForConsent && (
                  <li><button type="button" onClick={openSettings}>Cookie settings</button></li>
                )}
              </ul>
            </div>
          )}
        </div>

        <div className="footer-bottom">
          <p>&copy; {year} Shortas</p>
        </div>
      </div>
    </footer>
  );
};

export default Footer;
