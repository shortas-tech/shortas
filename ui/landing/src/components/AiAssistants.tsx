import React, { useState } from 'react';
import './AiAssistants.css';
import { ArrowRightIcon, SparklesIcon } from './Icons';
import { getDashboardUrl } from '../config/runtimeEnv';
import { DOCS_URL, EXTERNAL } from '../config/links';

const CLIENTS = ['Claude', 'Claude Code', 'Cursor', 'VS Code'];

interface AiScenario {
  id: string;
  label: string;
  prompt: string;
  toolName: string;
  toolMeta: string;
  replyPrefix: string;
  replyCode: string;
  replySuffix: string;
}

const SCENARIOS: AiScenario[] = [
  {
    id: 'routing',
    label: 'Device routing',
    prompt:
      'Make go.yourbrand.com/app send iPhone users to the App Store and everyone else to Google Play.',
    toolName: 'shortas · update_link',
    toolMeta: 'done',
    replyPrefix: 'Done. iPhone visitors to ',
    replyCode: 'go.yourbrand.com/app',
    replySuffix: ' now go to the App Store, and everyone else goes to Google Play.',
  },
  {
    id: 'split',
    label: 'Traffic split',
    prompt: 'Send 20% of go.yourbrand.com/pricing visitors to yourbrand.com/pricing-b.',
    toolName: 'shortas · update_link',
    toolMeta: 'done',
    replyPrefix: 'Updated ',
    replyCode: 'go.yourbrand.com/pricing',
    replySuffix: ' to route 20% of visitors to /pricing-b while the rest keep going to the main page.',
  },
  {
    id: 'bulk',
    label: 'Bulk create',
    prompt: 'Create short links for these 20 URLs and tag them q4-campaign.',
    toolName: 'shortas · create_links',
    toolMeta: '20 created',
    replyPrefix: 'Created 20 links tagged ',
    replyCode: 'q4-campaign',
    replySuffix: ' in your active workspace, ready to share.',
  },
];

const AiAssistants: React.FC = () => {
  const [scenarioId, setScenarioId] = useState<string>(SCENARIOS[0].id);
  const dashboard = getDashboardUrl().replace(/\/+$/, '');
  const activeScenario =
    SCENARIOS.find((s) => s.id === scenarioId) || SCENARIOS[0];

  return (
    <section id="ai" className="ai section">
      <div className="container">
        <div className="ai-showcase">
          <div className="ai-content">
            <div className="ai-text">
              <span className="section-eyebrow ai-eyebrow">
                <SparklesIcon width={14} height={14} aria-hidden="true" />
                AI assistants
              </span>
              <h2 className="section-title">Manage your links by asking</h2>
              <p className="section-subtitle">
                Connect Claude, Cursor or VS Code to your Shortas account. Ask which links did best this month,
                or have a hundred links created at once. The assistant can only do what you can do yourself.
              </p>

              <div className="ai-actions">
                <a href={`${dashboard}/ai`} className="btn btn-brand">
                  Connect an assistant
                  <ArrowRightIcon width={18} height={18} />
                </a>
                <a href={`${DOCS_URL}/api/mcp`} {...EXTERNAL} className="btn btn-secondary">
                  Read the guide
                </a>
              </div>

              <div className="ai-meta">
                <p className="pro-label">Included in the Pro plan</p>
                <div className="ai-clients-wrap">
                  <span className="ai-clients-label">Works with</span>
                  <ul className="ai-clients" aria-label="Works with">
                    {CLIENTS.map((c) => (
                      <li key={c} className="ai-client">
                        {c}
                      </li>
                    ))}
                  </ul>
                </div>
              </div>
            </div>

            <div className="ai-visual">
              <div className="ai-scenario-tabs" role="group" aria-label="Switch AI assistant example">
                {SCENARIOS.map((scenario) => (
                  <button
                    key={scenario.id}
                    type="button"
                    className={`ai-scenario-btn${scenario.id === activeScenario.id ? ' is-active' : ''}`}
                    aria-pressed={scenario.id === activeScenario.id}
                    onClick={() => setScenarioId(scenario.id)}
                  >
                    {scenario.label}
                  </button>
                ))}
              </div>

              <figure className="ai-chat" aria-label="Example conversation with an AI assistant">
                <figcaption className="ai-chat-caption">
                  <div className="ai-chat-chrome-dots" aria-hidden="true">
                    <span />
                    <span />
                    <span />
                  </div>
                  <span className="ai-chat-mcp-tag">MCP · OAuth sign-in</span>
                  <span className="example-label">Example</span>
                </figcaption>

                <div className="ai-chat-body">
                  <div className="ai-chat-message ai-chat-user">
                    {activeScenario.prompt}
                  </div>
                  <div className="ai-chat-tool">
                    <span className="ai-chat-tool-dot" aria-hidden="true" />
                    <span className="ai-chat-tool-name">{activeScenario.toolName}</span>
                    <span className="ai-chat-tool-status">{activeScenario.toolMeta}</span>
                  </div>
                  <div className="ai-chat-message ai-chat-assistant">
                    {activeScenario.replyPrefix}
                    <code>{activeScenario.replyCode}</code>
                    {activeScenario.replySuffix}
                  </div>
                </div>
              </figure>
            </div>
          </div>
        </div>
      </div>
    </section>
  );
};

export default AiAssistants;
