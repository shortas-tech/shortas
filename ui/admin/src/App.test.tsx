import type { Mock } from 'vitest';
import { render, screen } from '@testing-library/react';
import App from './App';
import { isAdmin, signIn } from './config/auth';
import { api } from './api';

vi.mock('./config/auth', () => ({
  signIn: vi.fn(),
  isAdmin: vi.fn(),
  signOut: vi.fn(),
  currentUser: () => ({ id: 'admin-1', email: 'alice@shortas.com' }),
  token: async () => 'token',
}));

vi.mock('./api', async () => ({
  ...(await vi.importActual<typeof import('./api')>('./api')),
  api: { overview: vi.fn() },
}));

const signedIn = signIn as Mock;
const admin = isAdmin as Mock;

beforeEach(() => {
  signedIn.mockResolvedValue(undefined);
  (api.overview as Mock).mockResolvedValue({
    users: 3,
    blocked_users: 0,
    users_by_plan: [],
    workspaces: 3,
    domains: 0,
    routes: { total: 0, active: 0, safety: 0, admin: 0, plan: 0 },
    generated_at: '2026-12-18T10:00:00Z',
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
