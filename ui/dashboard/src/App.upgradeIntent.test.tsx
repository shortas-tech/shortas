import { render, screen, waitFor } from '@testing-library/react';
import App from './App';
import { captureUpgradeIntent } from './utils/upgradeIntent';

const mockLogin = jest.fn(() => new Promise<void>(() => {}));
jest.mock('./config/auth', () => ({
  __esModule: true,
  login: (...args: unknown[]) => mockLogin(...(args as [])),
  initAuth: jest.fn(() => Promise.resolve(false)),
  getToken: jest.fn(),
  updateToken: jest.fn(),
  isAuthenticated: jest.fn(() => false),
  isInitialized: jest.fn(() => true),
}));
jest.mock('./config/development', () => ({ ...jest.requireActual('./config/development'), useMockData: false }));

beforeEach(() => {
  window.matchMedia = jest.fn().mockImplementation((query: string) => ({
    matches: false,
    media: query,
    addEventListener: jest.fn(),
    removeEventListener: jest.fn(),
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
