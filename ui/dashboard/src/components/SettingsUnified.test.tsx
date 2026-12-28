import { render, screen, fireEvent } from '@testing-library/react';
import Settings from './SettingsUnified';

const mockSetTheme = vi.fn();
let mockTheme = 'light';

vi.mock('../contexts/ThemeContext', () => ({
  useTheme: () => ({ theme: mockTheme, setTheme: mockSetTheme }),
}));

let mockPlan: any = null;
vi.mock('../contexts/WorkspaceContext', () => ({ useWorkspace: () => ({ plan: mockPlan, refreshEntitlements: vi.fn() }) }));
// The plan card's billing parts have their own tests (components/plans).
vi.mock('../services/api', () => ({ apiService: { billing: { checkout: vi.fn(), portal: vi.fn() } } }));
vi.mock('./plans/CheckoutReturn', () => ({ __esModule: true, default: () => null }));
vi.mock('./plans/PortalReturn', () => ({ __esModule: true, default: () => null }));

describe('SettingsUnified', () => {
  beforeEach(() => {
    mockSetTheme.mockClear();
    mockTheme = 'light';
    mockPlan = null;
  });

  it('shows the plan, its price, entitlements and usage including what is over the limit', () => {
    mockPlan = {
      plan: { id: 'p', key: 'pro', name: 'Pro', is_default: false, entitlements: {}, price: { amount_cents: 900, currency: 'EUR', interval: 'month' } },
      entitlements: { plan_key: 'pro', values: { conversions: true, custom_domains: 1, workspaces: null, workspace_members: 20, api: true } },
      usage: { custom_domains: { used: 1, suspended: 2 }, workspaces: { used: 4, suspended: 0 } },
    };
    render(<Settings />);
    expect(screen.getByText('Pro')).toBeInTheDocument();
    expect(screen.getByText(/€9\.00 \/ month/)).toBeInTheDocument();
    const row = (label: string) => screen.getByRole('row', { name: new RegExp(label) }).textContent;
    expect(row('Conversion tracking')).toContain('Included');
    expect(row('API access')).toContain('Included');
    expect(row('Custom domains')).toMatch(/1.*1.*2 suspended/);
    expect(row('^Workspaces')).toContain('Unlimited');
    expect(row('Workspace members')).toContain('20');
    expect(screen.getByText(/over your plan's limits/)).toBeInTheDocument();
  });

  it('shows route usage and this month\'s clicks with the reset date', () => {
    mockPlan = {
      plan: { id: 'p', key: 'free', name: 'Free', is_default: true, entitlements: {}, price: null },
      entitlements: { plan_key: 'free', values: { routes: 50, monthly_clicks: 10_000 } },
      usage: { routes: { used: 40, suspended: 3 }, monthly_clicks: { used: 7_200, suspended: 0 } },
      click_usage: { used: 7_200, resets_at: '2027-01-01T00:00:00Z' },
    };
    render(<Settings />);
    const row = (label: string) => screen.getByRole('row', { name: new RegExp(label) }).textContent;
    expect(row('^Routes')).toMatch(/50.*40.*3 suspended/);
    expect(row('Clicks this month')).toMatch(/10,000.*7,200.*Resets January 1/);
  });

  it('has a page title like the other pages', () => {
    render(<Settings />);
    expect(screen.getByRole('heading', { level: 1, name: 'Settings' })).toBeInTheDocument();
  });

  it('says so when the plan cannot be loaded', () => {
    render(<Settings />);
    expect(screen.getByText('Your plan could not be loaded.')).toBeInTheDocument();
  });

  it('marks the active theme option and shows the current theme label', () => {
    mockTheme = 'dark';
    render(<Settings />);

    expect(screen.getByRole('button', { name: /dark/i }).className).toContain('active');
    expect(screen.getByRole('button', { name: /light/i }).className).not.toContain('active');
    expect(screen.getByText('Dark', { selector: 'strong' })).toBeInTheDocument();
  });

  it('calls setTheme when a theme option is clicked', () => {
    render(<Settings />);
    fireEvent.click(screen.getByRole('button', { name: /dark/i }));
    expect(mockSetTheme).toHaveBeenCalledWith('dark');

    fireEvent.click(screen.getByRole('button', { name: /light/i }));
    expect(mockSetTheme).toHaveBeenCalledWith('light');
  });

  it('links to the account console page for password and two-factor authentication', () => {
    render(<Settings />);

    const changePassword = screen.getByRole('link', { name: /change password/i });
    expect(changePassword).toHaveAttribute('href', expect.stringContaining('/realms/shortas-dev/account/account-security/signing-in'));
    expect(changePassword).toHaveAttribute('target', '_blank');
    expect(changePassword).toHaveAttribute('rel', 'noopener noreferrer');

    // No identity providers are configured, so there are no social logins to manage.
    expect(screen.queryByText(/social logins/i)).not.toBeInTheDocument();
  });

  it('points the account links at the configured Keycloak and realm', () => {
    window.__APP_ENV__ = { REACT_APP_KEYCLOAK_URL: 'https://auth.example.com/', REACT_APP_KEYCLOAK_REALM: 'acme' };
    try {
      render(<Settings />);
      expect(screen.getByText('Change Password').closest('a')).toHaveAttribute(
        'href', 'https://auth.example.com/realms/acme/account/account-security/signing-in');
    } finally {
      delete window.__APP_ENV__;
    }
  });

  it('explains how to reset the password on Cognito, which has no account console', () => {
    window.__APP_ENV__ = { REACT_APP_AUTH_PROVIDER: 'cognito', REACT_APP_KEYCLOAK_URL: 'https://auth.example.com' };
    try {
      render(<Settings />);
      expect(screen.getByTestId('password-reset-guidance')).toHaveTextContent(/Forgot password.*sign-in page/);
      expect(screen.queryByRole('link', { name: /change password/i })).not.toBeInTheDocument();
      expect(document.querySelector('a[href*="/account"]')).toBeNull();
    } finally {
      delete window.__APP_ENV__;
    }
  });
});
