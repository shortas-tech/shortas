import React, { useState } from 'react';
import './AiAssistants.css';
import { ArrowRightIcon } from './Icons';
import { getDashboardUrl } from '../config/runtimeEnv';
import { track } from '../consent/analytics';
import { EXTERNAL, getGuideLink } from '../config/links';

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
  const guide = getGuideLink('aiAssistants');
  const activeScenario =
    SCENARIOS.find((s) => s.id === scenarioId) || SCENARIOS[0];

  return (
    <section id="ai" className="ai section">
      <div className="container">
        <div className="ai-content">
          <div>
            <div className="section-eyebrow-row">
              <span className="section-eyebrow">AI assistants</span>
              <p className="pro-label">Included in Pro and Agency</p>
            </div>
            <h2 className="section-title">Manage your links by asking</h2>
            <p className="section-subtitle">
              Connect Claude, Cursor or VS Code to your Shortas account. Ask which links did best this month,
              or have a hundred links created at once. The assistant can only do what you can do yourself.
            </p>

            <div className="ai-actions">
              <a href={`${dashboard}/ai`} className="btn btn-brand" onClick={() => track('start_free', { place: 'ai_assistants' })}>
                Connect an assistant
                <ArrowRightIcon width={18} height={18} />
              </a>
              {guide && (
                <a href={guide} {...EXTERNAL} className="btn ai-guide">
                  Read the guide
                </a>
              )}
            </div>

            <div className="ai-clients-row">
              <span className="small-label">Works with</span>
              <ul className="ai-clients" aria-label="Works with">
                {CLIENTS.map((c) => (
                  <li key={c}>{c}</li>
                ))}
              </ul>
            </div>
          </div>

          <figure className="ai-chat" aria-label="Example conversation with an AI assistant">
            <figcaption className="ai-chat-head">
              <div className="options" role="group" aria-label="Switch AI assistant example">
                {SCENARIOS.map((scenario) => (
                  <button
                    key={scenario.id}
                    type="button"
                    className={`option${scenario.id === activeScenario.id ? ' is-active' : ''}`}
                    aria-pressed={scenario.id === activeScenario.id}
                    onClick={() => setScenarioId(scenario.id)}
                  >
                    {scenario.label}
                  </button>
                ))}
              </div>
              <span className="example-label">Example</span>
            </figcaption>

            <dl className="ai-chat-body" aria-live="polite">
              <div>
                <dt className="small-label">Prompt</dt>
                <dd className="ai-chat-prompt">{activeScenario.prompt}</dd>
              </div>
              <div>
                <dt className="small-label">Action</dt>
                <dd className="ai-chat-tool">
                  <span className="ai-chat-tool-dot" aria-hidden="true" />
                  <span>{activeScenario.toolName}</span>
                  <span className="ai-chat-tool-status">{activeScenario.toolMeta}</span>
                </dd>
              </div>
              <div>
                <dt className="small-label">Result</dt>
                <dd className="ai-chat-reply">
                  {activeScenario.replyPrefix}
                  <code>{activeScenario.replyCode}</code>
                  {activeScenario.replySuffix}
                </dd>
              </div>
            </dl>
          </figure>
        </div>
      </div>
    </section>
  );
};

export default AiAssistants;
