import { render, screen, waitFor } from '@testing-library/react';
import App from './App';
import { captureUpgradeIntent } from './utils/upgradeIntent';

const mockLogin = vi.fn(() => new Promise<void>(() => {}));
vi.mock('./config/auth', () => ({
  __esModule: true,
  login: (...args: unknown[]) => mockLogin(...(args as [])),
  initAuth: vi.fn(() => Promise.resolve(false)),
  getToken: vi.fn(),
  updateToken: vi.fn(),
  isAuthenticated: vi.fn(() => false),
  isInitialized: vi.fn(() => true),
}));
vi.mock('./config/development', async () => ({ ...(await vi.importActual<typeof import('./config/development')>('./config/development')), useMockData: false }));

beforeEach(() => {
  window.matchMedia = vi.fn().mockImplementation((query: string) => ({
    matches: false,
    media: query,
    addEventListener: vi.fn(),
    removeEventListener: vi.fn(),
  })) as any;
  sessionStorage.clear();
  mockLogin.mockClear();
  window.history.replaceState(null, '', '/');
});

describe('App, signed out', () => {
  it('sends a visitor who came to buy a plan straight to sign-in', async () => {
    captureUpgradeIntent('?upgrade=pro');
    render(<App />);
    await waitFor(() => expect(mockLogin).toHaveBeenCalledWith());
  });

  it('shows the signed-out page otherwise', async () => {
    render(<App />);
    await waitFor(() => expect(window.location.pathname).toBe('/logged-out'));
    expect(mockLogin).not.toHaveBeenCalled();
    expect(screen.queryByText(/Initializing authentication/)).toBeNull();
  });
});
