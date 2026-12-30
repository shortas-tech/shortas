import type { Mock } from 'vitest';
import { render, screen, fireEvent, waitFor } from '@testing-library/react';
import LoggedOut from './LoggedOut';
import { login } from '../config/auth';

vi.mock('../config/auth', () => ({
  __esModule: true,
  login: vi.fn(),
}));

describe('LoggedOut', () => {
  afterEach(() => {
    vi.clearAllMocks();
  });

  it('starts sign-in when clicking Sign In', async () => {
    (login as Mock).mockResolvedValue(undefined);
    render(<LoggedOut onLogin={vi.fn()} />);

    fireEvent.click(screen.getByRole('button', { name: /sign in to dashboard/i }));

    await waitFor(() =>
      expect(login).toHaveBeenCalledWith()
    );
  });

  it('says so when sign-in fails to start', async () => {
    const consoleSpy = vi.spyOn(console, 'error').mockImplementation(() => {});
    (login as Mock).mockRejectedValue(new Error('popup blocked'));

    render(<LoggedOut onLogin={vi.fn()} />);
    fireEvent.click(screen.getByRole('button', { name: /sign in to dashboard/i }));

    await waitFor(() => expect(consoleSpy).toHaveBeenCalledWith('Login failed:', expect.any(Error)));
    expect(await screen.findByRole('alert')).toHaveTextContent(/can't sign you in right now/i);
    consoleSpy.mockRestore();
  });

  it('navigates to the landing page when clicking Visit Landing Page', () => {
    const original = window.location;
    // @ts-expect-error - jsdom location isn't directly reassignable
    delete window.location;
    window.location = { ...original, href: '' } as unknown as string & Location;

    render(<LoggedOut onLogin={vi.fn()} />);
    fireEvent.click(screen.getByRole('button', { name: /visit landing page/i }));

    expect(window.location.href).toBe('https://shortas.com');
    window.location = original as unknown as string & Location;
  });
});
