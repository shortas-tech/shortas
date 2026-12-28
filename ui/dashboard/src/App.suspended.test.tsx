import type { Mock, Mocked } from 'vitest';
import { act, render, screen, waitFor } from '@testing-library/react';
import App from './App';
import { apiService, ACCOUNT_SUSPENDED_EVENT } from './services/api';
import { initAuth, updateToken } from './config/auth';

vi.mock('./config/auth', () => ({
  __esModule: true,
  login: vi.fn(),
  initAuth: vi.fn(() => Promise.resolve(true)),
  getToken: vi.fn(),
  getRefreshToken: vi.fn(),
  getUserInfo: () => ({ name: 'Blocked User', email: 'blocked@example.com' }),
  hasRole: () => false,
  logout: vi.fn(),
  updateToken: vi.fn(),
  isAuthenticated: vi.fn(() => true),
  isInitialized: vi.fn(() => true),
}));
vi.mock('./config/development', async () => ({ ...(await vi.importActual<typeof import('./config/development')>('./config/development')), useMockData: false }));
vi.mock('./services/api', async () => {
  const actual = await vi.importActual<typeof import('./services/api')>('./services/api');
  return {
    ...actual,
    apiService: {
      ...actual.apiService,
      user: { me: vi.fn(), getInitializationStatus: vi.fn(), initialize: vi.fn() },
      workspaces: { ...actual.apiService.workspaces, list: vi.fn(() => Promise.resolve([])) },
      plans: { ...actual.apiService.plans, mine: vi.fn(() => new Promise(() => {})), forWorkspace: vi.fn() },
    },
  };
});

const user = apiService.user as Mocked<typeof apiService.user>;
const workspaces = apiService.workspaces.list as Mock;

// mockReset clears mock implementations before each test.
beforeEach(() => {
  (initAuth as Mock).mockResolvedValue(true);
  (updateToken as Mock).mockResolvedValue(true);
  workspaces.mockResolvedValue([]);
  (apiService.plans.mine as Mock).mockReturnValue(new Promise(() => {}));
  window.matchMedia = vi.fn().mockImplementation((query: string) => ({
    matches: false,
    media: query,
    addEventListener: vi.fn(),
    removeEventListener: vi.fn(),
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
      needs_initialization: false,
      has_workspaces: true,
      has_domains: true,
      has_user_settings: true,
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
