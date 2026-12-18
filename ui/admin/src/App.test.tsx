import { render, screen } from '@testing-library/react';
import App from './App';
import { isAdmin, signIn } from './config/keycloak';
import { api } from './api';

jest.mock('./config/keycloak', () => ({
  signIn: jest.fn(),
  isAdmin: jest.fn(),
  signOut: jest.fn(),
  currentUser: () => ({ id: 'admin-1', email: 'alice@shortas.com' }),
  token: async () => 'token',
}));

jest.mock('./api', () => ({
  ...jest.requireActual('./api'),
  api: { overview: jest.fn() },
}));

const signedIn = signIn as jest.Mock;
const admin = isAdmin as jest.Mock;

beforeEach(() => {
  signedIn.mockResolvedValue(undefined);
  (api.overview as jest.Mock).mockResolvedValue({
    users: 3,
    blockedUsers: 0,
    usersByPlan: [],
    workspaces: 3,
    domains: 0,
    routes: { total: 0, active: 0, safety: 0, admin: 0, plan: 0 },
    generatedAt: '2026-12-18T10:00:00Z',
  });
});

it('shows the overview to a system administrator', async () => {
  admin.mockReturnValue(true);
  render(<App />);
  expect(await screen.findByRole('heading', { name: 'Overview' })).toBeInTheDocument();
});

it('tells a signed-in user without the admin role that the panel is restricted', async () => {
  admin.mockReturnValue(false);
  render(<App />);
  expect(await screen.findByTestId('not-admin')).toHaveTextContent('Not a system administrator');
  expect(api.overview).not.toHaveBeenCalled();
});

it('shows why signing in failed', async () => {
  signedIn.mockRejectedValue(new Error('Keycloak unreachable'));
  render(<App />);
  expect(await screen.findByText('Keycloak unreachable')).toBeInTheDocument();
});
