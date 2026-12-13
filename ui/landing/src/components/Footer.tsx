import React from 'react';
import './Footer.css';
import { getSalesEmail } from '../config/runtimeEnv';
import { DOCS_URL, EXTERNAL, REPO_URL } from '../config/links';
import BrandMark from './BrandMark';

const Footer: React.FC = () => {
  const year = new Date().getFullYear();
  const salesEmail = getSalesEmail();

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

          <div className="footer-section">
            <h4>Documentation</h4>
            <ul>
              <li><a href={`${DOCS_URL}/api/conversion-tracking`} {...EXTERNAL}>Set up conversion tracking</a></li>
              <li><a href={`${DOCS_URL}/api/mcp`} {...EXTERNAL}>Connect an AI assistant</a></li>
              <li><a href={`${DOCS_URL}/api/`} {...EXTERNAL}>API reference</a></li>
              <li><a href={`${DOCS_URL}/architecture/`} {...EXTERNAL}>Architecture</a></li>
            </ul>
          </div>

          <div className="footer-section">
            <h4>Open source</h4>
            <ul>
              <li><a href={REPO_URL} {...EXTERNAL}>Source code</a></li>
              <li><a href={`${DOCS_URL}/deployment/`} {...EXTERNAL}>Self-hosting</a></li>
              <li><a href={`${REPO_URL}/issues`} {...EXTERNAL}>Report an issue</a></li>
              <li><a href={`${REPO_URL}/blob/main/LICENSE`} {...EXTERNAL}>MIT license</a></li>
            </ul>
          </div>
        </div>

        <div className="footer-bottom">
          <p>&copy; {year} Shortas</p>
        </div>
      </div>
    </footer>
  );
};

export default Footer;
