import React from 'react';
import './AiAssistants.css';
import { ArrowRightIcon } from './Icons';
import { getDashboardUrl } from '../config/runtimeEnv';
import { DOCS_URL, EXTERNAL } from '../config/links';

const CLIENTS = ['Claude', 'Claude Code', 'Cursor', 'VS Code'];

const AiAssistants: React.FC = () => {
  const dashboard = getDashboardUrl().replace(/\/+$/, '');

  return (
    <section id="ai" className="ai section">
      <div className="container">
        <div className="ai-content">
          <div className="ai-text">
            <span className="section-eyebrow">AI assistants</span>
            <h2 className="section-title">Manage your links by asking</h2>
            <p className="section-subtitle">
              Connect Claude, Cursor or VS Code to your Shortas account. Ask which links did best this month,
              or have a hundred links created at once. The assistant can only do what you can do yourself.
            </p>

            <div className="ai-actions">
              <a href={`${dashboard}/ai`} className="btn btn-primary">
                Connect an assistant
                <ArrowRightIcon width={18} height={18} />
              </a>
              <a href={`${DOCS_URL}/api/mcp`} {...EXTERNAL} className="btn btn-secondary">
                Read the guide
              </a>
            </div>
            <p className="pro-label">Included in the Pro plan</p>
          </div>

          <div className="ai-visual">
            <figure className="ai-chat" aria-label="Example conversation with an AI assistant">
              <figcaption className="ai-chat-caption">
                <span className="example-label">Example</span>
              </figcaption>
              <div className="ai-chat-message ai-chat-user">
                Make go.yourbrand.com/app send iPhone users to the App Store and everyone else to Google Play.
              </div>
              <div className="ai-chat-tool">
                <span className="ai-chat-tool-name">shortas · update_link</span>
                <span className="ai-chat-tool-status">done</span>
              </div>
              <div className="ai-chat-message ai-chat-assistant">
                Done. iPhone visitors to <code>go.yourbrand.com/app</code> now go to the App Store, and everyone
                else goes to Google Play.
              </div>
            </figure>
            <ul className="ai-clients" aria-label="Works with">
              {CLIENTS.map((c) => <li key={c} className="ai-client">{c}</li>)}
            </ul>
          </div>
        </div>
      </div>
    </section>
  );
};

export default AiAssistants;
