import { act, render, screen, waitFor } from '@testing-library/react';
import App from './App';
import { apiService, ACCOUNT_SUSPENDED_EVENT } from './services/api';
import keycloak, { initializeKeycloak } from './config/keycloak';

jest.mock('./config/keycloak', () => ({
  __esModule: true,
  default: { login: jest.fn(), logout: jest.fn(), updateToken: jest.fn(() => Promise.resolve(true)) },
  keycloakInitOptions: {},
  keycloakLoginOptions: {},
  initializeKeycloak: jest.fn(() => Promise.resolve(true)),
  getToken: jest.fn(),
  getRefreshToken: jest.fn(),
  getUserInfo: () => ({ name: 'Blocked User', email: 'blocked@example.com' }),
  hasRole: () => false,
  logout: jest.fn(),
  updateToken: jest.fn(),
  isAuthenticated: jest.fn(() => true),
  isInitialized: jest.fn(() => true),
}));
jest.mock('./config/development', () => ({ ...jest.requireActual('./config/development'), useMockData: false }));
jest.mock('./services/api', () => {
  const actual = jest.requireActual('./services/api');
  return {
    ...actual,
    apiService: {
      ...actual.apiService,
      user: { me: jest.fn(), getInitializationStatus: jest.fn(), initialize: jest.fn() },
      workspaces: { ...actual.apiService.workspaces, list: jest.fn(() => Promise.resolve([])) },
      plans: { ...actual.apiService.plans, mine: jest.fn(() => new Promise(() => {})), forWorkspace: jest.fn() },
    },
  };
});

const user = apiService.user as jest.Mocked<typeof apiService.user>;
const workspaces = apiService.workspaces.list as jest.Mock;

// react-scripts resets mock implementations before each test.
beforeEach(() => {
  (initializeKeycloak as jest.Mock).mockResolvedValue(true);
  (keycloak.updateToken as jest.Mock).mockResolvedValue(true);
  workspaces.mockResolvedValue([]);
  (apiService.plans.mine as jest.Mock).mockReturnValue(new Promise(() => {}));
  window.matchMedia = jest.fn().mockImplementation((query: string) => ({
    matches: false,
    media: query,
    addEventListener: jest.fn(),
    removeEventListener: jest.fn(),
  })) as any;
  window.history.replaceState(null, '', '/dashboard');
});

describe('App, account suspended', () => {
  it('shows the suspended screen and loads no workspace data', async () => {
    user.me.mockResolvedValue({ id: 'u', is_admin: false, is_blocked: true });
    render(<App />);
    expect(await screen.findByTestId('account-suspended')).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'Your account is suspended' })).toBeInTheDocument();
    expect(screen.getByRole('link', { name: /contact support/i })).toHaveAttribute(
      'href',
      expect.stringMatching(/^mailto:/)
    );
    expect(user.getInitializationStatus).not.toHaveBeenCalled();
    expect(workspaces).not.toHaveBeenCalled();
  });

  it('switches to the suspended screen when a later call is refused as suspended', async () => {
    user.me.mockResolvedValue({ id: 'u', is_admin: false, is_blocked: false });
    user.getInitializationStatus.mockResolvedValue({
      needsInitialization: false,
      hasWorkspaces: true,
      hasDomains: true,
      hasUserSettings: true,
    });
    render(<App />);
    await waitFor(() => expect(user.getInitializationStatus).toHaveBeenCalled());
    expect(screen.queryByTestId('account-suspended')).toBeNull();
    act(() => {
      window.dispatchEvent(new CustomEvent(ACCOUNT_SUSPENDED_EVENT));
    });
    expect(await screen.findByTestId('account-suspended')).toBeInTheDocument();
  });

  it('treats a refused setup check as suspended', async () => {
    user.me.mockRejectedValue(new Error('offline'));
    user.getInitializationStatus.mockRejectedValue({
      response: { status: 403, data: { code: 'ACCOUNT_SUSPENDED' } },
    });
    render(<App />);
    expect(await screen.findByTestId('account-suspended')).toBeInTheDocument();
    expect(workspaces).not.toHaveBeenCalled();
  });
});
