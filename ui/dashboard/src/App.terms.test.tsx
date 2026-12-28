import type { Mock, Mocked } from 'vitest';
import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import App from './App';
import { apiService, TERMS_NOT_ACCEPTED_EVENT } from './services/api';
import { initAuth, logout, updateToken } from './config/auth';
import { captureUpgradeIntent, peekUpgradeIntent } from './utils/upgradeIntent';

vi.mock('./config/auth', () => ({
  __esModule: true,
  login: vi.fn(),
  initAuth: vi.fn(),
  getToken: vi.fn(),
  getRefreshToken: vi.fn(),
  getUserInfo: () => ({ name: 'Ana', email: 'ana@example.com' }),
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
      user: { me: vi.fn(), acceptTerms: vi.fn(), getInitializationStatus: vi.fn(), initialize: vi.fn() },
      domains: { ...actual.apiService.domains, listShared: vi.fn() },
      invitations: { ...actual.apiService.invitations, previewByToken: vi.fn() },
      workspaces: { ...actual.apiService.workspaces, list: vi.fn() },
      plans: { ...actual.apiService.plans, mine: vi.fn(), forWorkspace: vi.fn() },
    },
  };
});

const user = apiService.user as Mocked<typeof apiService.user>;
const me = (terms?: object) => ({ id: 'u', is_admin: false, is_blocked: false, terms }) as any;
const pending = { version: '2027-01-15', required: true, previously_accepted: false };
const accepted = { version: '2027-01-15', required: false, previously_accepted: false };
const setUp = (needsInitialization: boolean) =>
  user.getInitializationStatus.mockResolvedValue({ needs_initialization: needsInitialization, has_workspaces: !needsInitialization, has_domains: false, has_user_settings: true } as any);

const box = () => screen.getByRole('checkbox', { name: /I agree to the Terms/ });
const submit = () => fireEvent.click(screen.getByRole('button', { name: 'Accept and continue' }));

// mockReset clears mock implementations before each test.
beforeEach(() => {
  (initAuth as Mock).mockResolvedValue(true);
  (updateToken as Mock).mockResolvedValue(true);
  (apiService.workspaces.list as Mock).mockResolvedValue([]);
  (apiService.domains.listShared as Mock).mockResolvedValue([]);
  (apiService.plans.mine as Mock).mockReturnValue(new Promise(() => {}));
  user.acceptTerms.mockResolvedValue(undefined);
  window.matchMedia = vi.fn().mockImplementation((query: string) => ({
    matches: false, media: query, addEventListener: vi.fn(), removeEventListener: vi.fn(),
  })) as any;
  window.__APP_ENV__ = { REACT_APP_LANDING_URL: 'https://example.com' };
  sessionStorage.clear();
  window.history.replaceState(null, '', '/dashboard');
});
afterEach(() => { delete window.__APP_ENV__; });

describe('App, Terms to accept', () => {
  it('asks a new user first, and starts the setup after they accept', async () => {
    user.me.mockResolvedValueOnce(me(pending)).mockResolvedValue(me(accepted));
    setUp(true);
    render(<App />);
    expect(await screen.findByRole('heading', { name: 'Before you start' })).toBeInTheDocument();
    expect(user.getInitializationStatus).not.toHaveBeenCalled();
    expect(apiService.workspaces.list).not.toHaveBeenCalled();

    fireEvent.click(box());
    submit();
    expect(await screen.findByRole('heading', { name: 'Configure Your Domain' })).toBeInTheDocument();
    expect(user.acceptTerms).toHaveBeenCalledExactlyOnceWith('2027-01-15');
  });

  it('links to what is agreed to, and to the privacy policy apart from it', async () => {
    user.me.mockResolvedValue(me(pending));
    render(<App />);
    await screen.findByTestId('terms-acceptance');
    const href = (name: string) => screen.getByRole('link', { name }).getAttribute('href');
    expect(href('Terms')).toBe('https://example.com/terms/');
    expect(href('data processing agreement')).toBe('https://example.com/dpa/');
    expect(href('privacy policy')).toBe('https://example.com/privacy/');
    expect(document.querySelector('label')).not.toHaveTextContent(/privacy/i);
  });

  it('does not go on without the box ticked, and says why', async () => {
    user.me.mockResolvedValue(me(pending));
    render(<App />);
    await screen.findByTestId('terms-acceptance');
    expect(box()).not.toBeChecked();
    submit();
    expect(screen.getByRole('alert')).toHaveTextContent('Tick the box');
    expect(user.acceptTerms).not.toHaveBeenCalled();
  });

  it('lets a user who does not agree sign out', async () => {
    user.me.mockResolvedValue(me(pending));
    render(<App />);
    fireEvent.click(await screen.findByRole('button', { name: 'Sign out' }));
    expect(logout).toHaveBeenCalled();
    expect(user.acceptTerms).not.toHaveBeenCalled();
  });

  it('returns an invited member to the invitation', async () => {
    window.history.replaceState(null, '', '/invite/abc');
    user.me.mockResolvedValueOnce(me(pending)).mockResolvedValue(me(accepted));
    setUp(true);
    (apiService.invitations.previewByToken as Mock).mockResolvedValue({
      workspace_name: 'Team Rocket', inviter_name: 'Boss', role: 'Member', invited_email: 'ana@example.com', status: 'Pending',
    });
    render(<App />);
    await screen.findByTestId('terms-acceptance');
    fireEvent.click(box());
    submit();
    expect((await screen.findAllByText(/Team Rocket/)).length).toBeGreaterThan(0);
    expect(window.location.pathname).toBe('/invite/abc');
  });

  it('keeps the plan a new user came to buy', async () => {
    captureUpgradeIntent('?upgrade=agency');
    user.me.mockResolvedValueOnce(me(pending)).mockResolvedValue(me(accepted));
    setUp(true);
    render(<App />);
    await screen.findByTestId('terms-acceptance');
    fireEvent.click(box());
    submit();
    await screen.findByRole('heading', { name: 'Configure Your Domain' });
    expect(peekUpgradeIntent()).toBe('agency');
  });

  it('shows the new version when it changed while the page was open', async () => {
    user.me.mockResolvedValueOnce(me(pending)).mockResolvedValue(me({ ...pending, version: '2027-02-01' }));
    user.acceptTerms.mockRejectedValueOnce({ response: { status: 409 } });
    render(<App />);
    await screen.findByText('Terms of 2027-01-15');
    fireEvent.click(box());
    submit();
    expect(await screen.findByText('Terms of 2027-02-01')).toBeInTheDocument();
    expect(await screen.findByRole('alert')).toHaveTextContent('changed while this page was open');
    expect(box()).not.toBeChecked();
  });

  it('can be tried again when saving fails', async () => {
    user.me.mockResolvedValue(me(pending));
    user.acceptTerms.mockRejectedValueOnce(new Error('offline'));
    render(<App />);
    await screen.findByTestId('terms-acceptance');
    fireEvent.click(box());
    submit();
    expect(await screen.findByRole('alert')).toHaveTextContent('Try again');
    expect(screen.getByRole('button', { name: 'Accept and continue' })).toBeEnabled();
  });

  it('comes back in an open tab when a request is refused, saying that the Terms changed', async () => {
    user.me.mockResolvedValueOnce(me(accepted)).mockResolvedValue(me({ version: '2027-06-01', required: true, previously_accepted: true }));
    setUp(false);
    render(<App />);
    await waitFor(() => expect(user.getInitializationStatus).toHaveBeenCalled());
    expect(screen.queryByTestId('terms-acceptance')).toBeNull();
    act(() => { window.dispatchEvent(new CustomEvent(TERMS_NOT_ACCEPTED_EVENT)); });
    expect(await screen.findByRole('heading', { name: 'Our Terms have changed' })).toBeInTheDocument();
  });

  it('asks nobody in an environment without Terms', async () => {
    user.me.mockResolvedValue(me());
    setUp(true);
    render(<App />);
    expect(await screen.findByRole('heading', { name: 'Configure Your Domain' })).toBeInTheDocument();
  });
});
