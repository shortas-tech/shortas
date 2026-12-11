import React from 'react';
import './OpenSource.css';
import { GithubIcon } from './Icons';
import { DOCS_URL, EXTERNAL, REPO_URL } from '../config/links';

const OpenSource: React.FC = () => {
  return (
    <section id="open-source" className="open-source section">
      <div className="container">
        <span className="section-eyebrow">Open source</span>
        <h2 className="section-title">Never locked in</h2>
        <p className="section-subtitle">
          Shortas is open source under the MIT license. Read the code, or run it on your own servers for
          free if you ever want to leave the hosted service.
        </p>
        <div className="open-source-actions">
          <a href={REPO_URL} {...EXTERNAL} className="btn btn-secondary">
            <GithubIcon width={18} height={18} />
            View source code
          </a>
          <a href={`${DOCS_URL}/deployment/`} {...EXTERNAL} className="btn btn-secondary">
            Self-hosting guide
          </a>
        </div>
      </div>
    </section>
  );
};

export default OpenSource;
