import React from 'react';
import './OpenSource.css';
import { GithubIcon } from './Icons';
import { DOCS_URL, EXTERNAL, REPO_URL } from '../config/links';

const OpenSource: React.FC = () => {
  return (
    <section id="open-source" className="open-source section">
      <div className="container">
        <div className="open-source-card">
          <div className="open-source-body">
            <div className="open-source-badges">
              <span className="section-eyebrow">Open source</span>
              <span className="open-source-license">MIT license</span>
            </div>
            <h2 className="section-title">Prefer to run it yourself?</h2>
            <p className="section-subtitle">
              The open-source edition of Shortas is free to run on your own servers, under the MIT license. It has
              custom domains, routing, analytics and conversion tracking. Newer features, such as AI assistants,
              are only in the hosted service.
            </p>
          </div>
          <div className="open-source-actions">
            <a href={REPO_URL} {...EXTERNAL} className="btn btn-primary">
              <GithubIcon width={18} height={18} />
              View source code
            </a>
            <a href={`${DOCS_URL}/deployment/`} {...EXTERNAL} className="btn btn-secondary">
              Self-hosting guide
            </a>
          </div>
        </div>
      </div>
    </section>
  );
};

export default OpenSource;
