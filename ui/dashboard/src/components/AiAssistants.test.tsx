import { render, screen, fireEvent } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import AiAssistants from './AiAssistants';

let mockWorkspaceState: any = {};

jest.mock('../contexts/WorkspaceContext', () => ({
  useWorkspace: () => mockWorkspaceState,
}));

const userPlan = (mcp: boolean) => ({
  plan: { key: 'x', name: 'X' },
  entitlements: { planKey: 'x', values: { mcp } },
  usage: {},
});

const renderPage = () =>
  render(
    <MemoryRouter>
      <AiAssistants />
    </MemoryRouter>
  );

describe('AiAssistants', () => {
  beforeEach(() => {
    window.__APP_ENV__ = { REACT_APP_PROXY_API_URL: 'https://api.example.com/', REACT_APP_KEYCLOAK_URL: 'https://auth.example.com', REACT_APP_KEYCLOAK_REALM: 'shortas' };
    mockWorkspaceState = { plan: userPlan(true) };
  });

  afterEach(() => {
    delete window.__APP_ENV__;
  });

  it('shows the MCP server address from the API host', () => {
    renderPage();
    expect(screen.getByLabelText('MCP server address')).toHaveTextContent('https://api.example.com/mcp');
  });

  it('shows the setup for the chosen client', () => {
    renderPage();
    expect(screen.getByRole('tab', { name: 'Claude' })).toHaveAttribute('aria-selected', 'true');

    fireEvent.click(screen.getByRole('tab', { name: 'Claude Code' }));
    expect(screen.getByLabelText('Claude Code command')).toHaveTextContent(
      'claude mcp add --transport http --scope user shortas https://api.example.com/mcp'
    );

    fireEvent.click(screen.getByRole('tab', { name: 'Cursor' }));
    expect(JSON.parse(screen.getByLabelText('Cursor configuration').textContent ?? '')).toEqual({
      mcpServers: { shortas: { url: 'https://api.example.com/mcp' } },
    });
  });

  it('has mcp-remote register without a secret, which Keycloak requires', () => {
    renderPage();
    fireEvent.click(screen.getByRole('tab', { name: 'Other' }));
    const { args } = JSON.parse(screen.getByLabelText('mcp-remote configuration').textContent ?? '').mcpServers.shortas;
    expect(args.slice(0, 4)).toEqual(['-y', 'mcp-remote', 'https://api.example.com/mcp', '--static-oauth-client-metadata']);
    expect(JSON.parse(args[4])).toEqual({ token_endpoint_auth_method: 'none' });
  });

  it('links to the applications page of the account console', () => {
    renderPage();
    expect(screen.getByRole('link', { name: /open account console/i })).toHaveAttribute(
      'href',
      'https://auth.example.com/realms/shortas/account/applications'
    );
  });

  it('has no account-console link on Cognito', () => {
    window.__APP_ENV__ = { ...window.__APP_ENV__, REACT_APP_AUTH_PROVIDER: 'cognito' };
    renderPage();
    expect(screen.queryByRole('link', { name: /open account console/i })).not.toBeInTheDocument();
    expect(screen.getByText("Remove Shortas in your assistant's settings.")).toBeInTheDocument();
  });

  it('shows an upgrade hint only when the plan lacks MCP', () => {
    mockWorkspaceState = { plan: userPlan(false) };
    const { unmount } = renderPage();
    expect(screen.getByText(/part of the Pro and Agency plans/i)).toBeInTheDocument();
    unmount();

    mockWorkspaceState = { plan: userPlan(true) };
    renderPage();
    expect(screen.queryByText(/part of the Pro and Agency plans/i)).toBeNull();
  });
});
