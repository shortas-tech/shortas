import React, { useState } from 'react';
import { Check, Copy } from 'lucide-react';
import { getAccountUrl, getProxyApiUrl } from '../config/runtimeEnv';
import { useEntitlement } from '../hooks/useEntitlement';
import LedgerSection from './LedgerSection';
import { UpgradeHint } from './plans/PlanHints';
import Snippet from './conversions/Snippet';
import './conversions/Conversions.css';
import './AiAssistants.css';

/** The MCP server's address: the API host followed by `/mcp`. */
export const mcpServerUrl = (): string => `${getProxyApiUrl().replace(/\/+$/, '')}/mcp`;

/** Without this, mcp-remote registers as a client with a secret, which Keycloak refuses. */
const MCP_REMOTE_OPTIONS = ['--static-oauth-client-metadata', '{"token_endpoint_auth_method":"none"}'];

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
        <p>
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
        <p>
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
        <p>Then open Cursor's MCP settings and choose <strong>Login</strong> next to Shortas.</p>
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
        <p>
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
          code={JSON.stringify({ mcpServers: { shortas: { command: 'npx', args: ['-y', 'mcp-remote', url, ...MCP_REMOTE_OPTIONS] } } }, null, 2)}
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
            message="Using Shortas from AI assistants is part of the Pro and Agency plans. You can connect, but every request is refused until your own plan includes it."
          />
        )}

        <LedgerSection
          title="Server address"
          summary="Sign in with your Shortas account when the assistant asks. No API key or client ID is needed."
        >
          <Snippet label="MCP server address" code={url} />
        </LedgerSection>

        <LedgerSection title="Connect your assistant">
          <div className="ledger-tabs" role="tablist" aria-label="AI assistant">
            {CLIENTS.map((c) => (
              <button
                key={c.id}
                type="button"
                role="tab"
                aria-selected={c.id === client}
                className={`ledger-tab${c.id === client ? ' active' : ''}`}
                onClick={() => setClient(c.id)}
              >
                {c.name}
              </button>
            ))}
          </div>
          <div role="tabpanel" aria-label={guide.name}>{guide.steps(url)}</div>
        </LedgerSection>

        <LedgerSection
          title="What to ask"
          summary="The assistant acts in your personal workspace unless you name another one, within your role and your plan's limits. Click any example to copy it."
        >
          <ul className="ledger-rows">
            {EXAMPLES.map((e) => {
              const isCopied = copiedExample === e;
              return (
                <li key={e}>
                  <button
                    type="button"
                    className={`ai-example${isCopied ? ' copied' : ''}`}
                    onClick={() => copyExample(e)}
                    title={isCopied ? 'Copied!' : 'Click to copy prompt'}
                  >
                    <span>“{e}”</span>
                    {isCopied ? <Check size={14} aria-hidden="true" /> : <Copy size={14} aria-hidden="true" />}
                  </button>
                </li>
              );
            })}
          </ul>
          <p>
            It cannot delete links, block them, change their short path or domain, or manage domains, workspaces, members
            or conversions. Use the dashboard for those.
          </p>
        </LedgerSection>

        <LedgerSection title="Disconnect">
          {accountUrl ? (
            <>
              <p>
                Remove Shortas in your assistant's settings. To revoke an assistant's access on the Shortas side, remove
                it under <strong>Applications</strong> in your account console.
              </p>
              <a className="btn btn-outline cv-more" href={`${accountUrl}/applications`} target="_blank" rel="noopener noreferrer">
                Open account console
              </a>
            </>
          ) : (
            <p>Remove Shortas in your assistant's settings.</p>
          )}
        </LedgerSection>
      </div>
    </div>
  );
};

export default AiAssistants;
