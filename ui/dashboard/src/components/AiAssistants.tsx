import React, { useState } from 'react';
import { Bot, Check, Copy, Plug, ShieldOff, Sparkles } from 'lucide-react';
import { getAccountUrl, getProxyApiUrl } from '../config/runtimeEnv';
import { useEntitlement } from '../hooks/useEntitlement';
import { UpgradeHint } from './plans/PlanHints';
import Snippet from './conversions/Snippet';
import './conversions/Conversions.css';

/** The MCP server's address: the API host followed by `/mcp`. */
export const mcpServerUrl = (): string => `${getProxyApiUrl().replace(/\/+$/, '')}/mcp`;

type ClientId = 'claude' | 'claude-code' | 'cursor' | 'vscode' | 'other';

interface ClientGuide {
  id: ClientId;
  name: string;
  steps: (url: string) => React.ReactNode;
}

const CLIENTS: ClientGuide[] = [
  {
    id: 'claude',
    name: 'Claude',
    steps: (url) => (
      <>
        <ol className="ai-steps">
          <li>In Claude.ai or Claude Desktop, open <strong>Settings → Connectors</strong> and choose <strong>Add custom connector</strong>.</li>
          <li>Enter the name <code>Shortas</code> and the server address below, then choose <strong>Add</strong>.</li>
          <li>Choose <strong>Connect</strong> next to the new connector and sign in.</li>
          <li>In a chat, open the tools menu below the message box and make sure <strong>Shortas</strong> is switched on.</li>
        </ol>
        <Snippet label="server address" code={url} />
        <p className="ai-note">
          Connectors added on Claude.ai also work in Claude Desktop and the Claude mobile apps. On Team and
          Enterprise plans, an organization owner adds the connector once; each member then connects with their
          own Shortas account.
        </p>
      </>
    ),
  },
  {
    id: 'claude-code',
    name: 'Claude Code',
    steps: (url) => (
      <>
        <p>Add the server for all your projects:</p>
        <Snippet label="Claude Code command" code={`claude mcp add --transport http --scope user shortas ${url}`} />
        <p className="ai-note">
          Then, in a Claude Code session, run <code>/mcp</code>, select <strong>shortas</strong> and
          choose <strong>Authenticate</strong>. Leave out <code>--scope user</code> to add it to the current
          project only.
        </p>
      </>
    ),
  },
  {
    id: 'cursor',
    name: 'Cursor',
    steps: (url) => (
      <>
        <p>
          Add the server to <code>~/.cursor/mcp.json</code> (all projects) or <code>.cursor/mcp.json</code> (one
          project):
        </p>
        <Snippet
          label="Cursor configuration"
          code={JSON.stringify({ mcpServers: { shortas: { url } } }, null, 2)}
        />
        <p className="ai-note">Then open Cursor's MCP settings and choose <strong>Login</strong> next to Shortas.</p>
      </>
    ),
  },
  {
    id: 'vscode',
    name: 'VS Code',
    steps: (url) => (
      <>
        <p>
          Run <strong>MCP: Add Server</strong> from the Command Palette and choose <strong>HTTP</strong>, or add
          the server to <code>.vscode/mcp.json</code>:
        </p>
        <Snippet
          label="VS Code configuration"
          code={JSON.stringify({ servers: { shortas: { type: 'http', url } } }, null, 2)}
        />
        <p className="ai-note">
          Start the server, allow VS Code to sign in when it asks, and use the Shortas tools from Copilot Chat in
          agent mode.
        </p>
      </>
    ),
  },
  {
    id: 'other',
    name: 'Other',
    steps: (url) => (
      <>
        <p>
          Any client that supports remote MCP servers over Streamable HTTP with OAuth sign-in works: give it the
          server address.
        </p>
        <Snippet label="server address" code={url} />
        <p>
          A client that can only start local (stdio) servers can use the <code>mcp-remote</code> bridge, which
          needs Node.js:
        </p>
        <Snippet
          label="mcp-remote configuration"
          code={JSON.stringify({ mcpServers: { shortas: { command: 'npx', args: ['-y', 'mcp-remote', url] } } }, null, 2)}
        />
      </>
    ),
  },
];

const EXAMPLES = [
  'Shorten https://example.com/spring-sale as /spring.',
  'Create short links for these 20 URLs and tag them q4-campaign.',
  'Which of my links got the most clicks this month?',
  'Make /app send iPhone users to the App Store and Android users to Google Play.',
  'Send 20% of /pricing’s visitors to https://example.com/pricing-b.',
  'How many more links can I create on my plan?',
];

const AiAssistants: React.FC = () => {
  const { loaded, locked } = useEntitlement('mcp');
  const [client, setClient] = useState<ClientId>('claude');
  const [copiedExample, setCopiedExample] = useState<string | null>(null);
  const url = mcpServerUrl();
  const accountUrl = getAccountUrl();
  const guide = CLIENTS.find((c) => c.id === client) ?? CLIENTS[0];

  const copyExample = async (text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setCopiedExample(text);
      setTimeout(() => setCopiedExample((cur) => (cur === text ? null : cur)), 1800);
    } catch {
      // Clipboard may be unavailable in insecure contexts.
    }
  };

  return (
    <>
      <style>{styles}</style>
      <div className="container">
        <div className="page-narrow ai-page">
          <div className="page-header">
            <div className="page-title-section">
              <h1 className="page-title">AI assistants</h1>
              <p className="page-subtitle">
                Create, update, search and analyze your links from Claude, Cursor, VS Code and other MCP clients
              </p>
            </div>
          </div>

          {loaded && locked && (
            <UpgradeHint
              entitlement="mcp"
              message="Using Shortas from AI assistants is part of the Pro plan. You can connect, but every request is refused until your own plan includes it."
            />
          )}

          <div className="card" style={{ marginBottom: '1.5rem' }}>
            <div className="card-header">
              <h3 className="card-title"><Plug size={20} />Server address</h3>
              <p className="card-subtitle">
                Sign in with your Shortas account when the assistant asks. No API key or client ID is needed.
              </p>
            </div>
            <div className="card-body">
              <Snippet label="MCP server address" code={url} />
            </div>
          </div>

          <div className="card" style={{ marginBottom: '1.5rem' }}>
            <div className="card-header">
              <h3 className="card-title"><Bot size={20} />Connect your assistant</h3>
            </div>
            <div className="card-body">
              <div className="ai-clients" role="tablist" aria-label="AI assistant">
                {CLIENTS.map((c) => (
                  <button
                    key={c.id}
                    type="button"
                    role="tab"
                    aria-selected={c.id === client}
                    className={`ai-client-tab ${c.id === client ? 'active' : ''}`}
                    onClick={() => setClient(c.id)}
                  >
                    {c.name}
                  </button>
                ))}
              </div>
              <div key={guide.id} className="ai-tabpanel" role="tabpanel" aria-label={guide.name}>
                {guide.steps(url)}
              </div>
            </div>
          </div>

          <div className="card" style={{ marginBottom: '1.5rem' }}>
            <div className="card-header">
              <h3 className="card-title"><Sparkles size={20} />What to ask</h3>
              <p className="card-subtitle">
                The assistant acts in your personal workspace unless you name another one, within your role and
                your plan's limits. Click any example to copy it.
              </p>
            </div>
            <div className="card-body">
              <ul className="ai-examples">
                {EXAMPLES.map((e) => {
                  const isCopied = copiedExample === e;
                  return (
                    <li key={e} className="ai-example-item">
                      <button
                        type="button"
                        className={`ai-example-btn${isCopied ? ' copied' : ''}`}
                        onClick={() => copyExample(e)}
                        title={isCopied ? 'Copied!' : 'Click to copy prompt'}
                      >
                        <span className="ai-example-text">“{e}”</span>
                        <span className="ai-example-copy" aria-hidden="true">
                          {isCopied ? <Check size={14} /> : <Copy size={14} />}
                        </span>
                      </button>
                    </li>
                  );
                })}
              </ul>
              <p className="ai-note">
                It cannot delete links, block them, change their short path or domain, or manage domains,
                workspaces, members or conversions. Use the dashboard for those.
              </p>
            </div>
          </div>

          <div className="card" style={{ marginBottom: '1.5rem' }}>
            <div className="card-header">
              <h3 className="card-title"><ShieldOff size={20} />Disconnect</h3>
            </div>
            <div className="card-body">
              {accountUrl ? (
                <>
                  <p style={{ marginTop: 0 }}>
                    Remove Shortas in your assistant's settings. To revoke an assistant's access on the Shortas side,
                    remove it under <strong>Applications</strong> in your account console.
                  </p>
                  <a className="btn btn-outline btn-sm" href={`${accountUrl}/applications`} target="_blank" rel="noopener noreferrer">
                    Open account console
                  </a>
                </>
              ) : (
                <p style={{ marginTop: 0 }}>Remove Shortas in your assistant's settings.</p>
              )}
            </div>
          </div>
        </div>
      </div>
    </>
  );
};

const styles = `
  /* Bootstrap's .card sets its own dark text colour, which ignores the theme. */
  .ai-page .card { color: var(--text-primary); }
  .ai-page .cv-snippet pre { color: var(--text-primary); }
  .ai-clients {
    display: inline-flex;
    flex-wrap: wrap;
    gap: 0.25rem;
    padding: 3px;
    margin-bottom: 1.25rem;
    background: var(--bg-tertiary);
    border: 1px solid var(--border-primary);
    border-radius: var(--radius-lg);
  }
  .ai-client-tab {
    padding: 0.4rem 0.85rem;
    border: none;
    border-radius: var(--radius-md);
    background: transparent;
    color: var(--text-secondary);
    font-size: 0.8125rem;
    font-weight: 600;
    cursor: pointer;
    transition: background var(--transition-fast), color var(--transition-fast), box-shadow var(--transition-fast);
  }
  .ai-client-tab:hover:not(.active) {
    color: var(--text-primary);
  }
  .ai-client-tab.active {
    background: var(--bg-elevated);
    color: var(--color-primary);
    box-shadow: var(--shadow-sm);
  }
  .ai-tabpanel {
    animation: fadeSlideUp 0.18s cubic-bezier(0.16, 1, 0.3, 1);
  }
  .ai-steps { padding-left: 1.25rem; margin: 0 0 1rem; }
  .ai-steps li { margin-bottom: 0.5rem; line-height: 1.55; }
  .ai-note { font-size: 0.84rem; margin: 0.75rem 0 0; color: var(--text-muted); line-height: 1.5; }
  .ai-examples {
    list-style: none;
    padding: 0;
    margin: 0;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(280px, 1fr));
    gap: 0.5rem;
  }
  .ai-example-item { margin: 0; }
  .ai-example-btn {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 0.625rem;
    padding: 0.65rem 0.8rem;
    border: 1px solid var(--border-primary);
    border-radius: var(--radius-lg);
    background: var(--bg-primary);
    color: var(--text-primary);
    font-size: 0.8125rem;
    line-height: 1.45;
    text-align: left;
    cursor: pointer;
    transition: border-color var(--transition-fast), background var(--transition-fast), transform var(--transition-fast);
  }
  .ai-example-btn:hover {
    border-color: var(--color-primary);
    background: var(--bg-tertiary);
    transform: translateY(-1px);
  }
  .ai-example-btn.copied {
    border-color: var(--color-success);
    background: var(--color-success-light);
  }
  .ai-example-text { flex: 1; }
  .ai-example-copy {
    flex-shrink: 0;
    color: var(--text-muted);
    margin-top: 2px;
    transition: color var(--transition-fast);
  }
  .ai-example-btn:hover .ai-example-copy { color: var(--color-primary); }
  .ai-example-btn.copied .ai-example-copy { color: var(--color-success); }
`;

export default AiAssistants;
