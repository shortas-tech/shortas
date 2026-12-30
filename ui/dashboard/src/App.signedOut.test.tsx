import { act, fireEvent, render, screen } from '@testing-library/react';
import App from './App';

const mockLogin = vi.fn(() => new Promise<void>(() => {}));
const mockInitAuth = vi.fn<() => Promise<boolean | null>>();
vi.mock('./config/auth', () => ({
  __esModule: true,
  login: (...args: unknown[]) => mockLogin(...(args as [])),
  initAuth: () => mockInitAuth(),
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
  mockInitAuth.mockReset();
  window.history.replaceState(null, '', '/');
});

describe('App, signed out', () => {
  it('shows nothing to click while the browser leaves for the provider', async () => {
    mockInitAuth.mockResolvedValue(null);
    render(<App />);
    await act(async () => {});
    expect(screen.getByText(/Initializing authentication/)).toBeInTheDocument();
    expect(screen.queryByRole('button')).toBeNull();
    expect(window.location.pathname).toBe('/');
  });

  it('keeps the signed-out page until the user chooses to sign in', async () => {
    mockInitAuth.mockResolvedValue(false);
    window.history.replaceState(null, '', '/logged-out');
    sessionStorage.setItem('shortas.upgradeIntent', 'pro');
    render(<App />);
    const signIn = await screen.findByRole('button', { name: /sign in/i });
    expect(mockLogin).not.toHaveBeenCalled();
    fireEvent.click(signIn);
    expect(mockLogin).toHaveBeenCalledWith();
  });

  it('says that sign-in is unavailable after a failed attempt, and does not start another', async () => {
    mockInitAuth.mockRejectedValue(new Error('Sign-in is not available'));
    render(<App />);
    expect(await screen.findByTestId('sign-in-unavailable')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /try again/i })).toBeInTheDocument();
    expect(mockInitAuth).toHaveBeenCalledTimes(1);
    expect(mockLogin).not.toHaveBeenCalled();
  });
});
