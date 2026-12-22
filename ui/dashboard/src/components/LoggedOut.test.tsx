import { render, screen, fireEvent, waitFor } from '@testing-library/react';
import LoggedOut from './LoggedOut';
import { login } from '../config/auth';

jest.mock('../config/auth', () => ({
  __esModule: true,
  login: jest.fn(),
}));

describe('LoggedOut', () => {
  afterEach(() => {
    jest.clearAllMocks();
  });

  it('starts sign-in when clicking Sign In', async () => {
    (login as jest.Mock).mockResolvedValue(undefined);
    render(<LoggedOut onLogin={jest.fn()} />);

    fireEvent.click(screen.getByRole('button', { name: /sign in to dashboard/i }));

    await waitFor(() =>
      expect(login).toHaveBeenCalledWith()
    );
  });

  it('logs an error when sign-in fails to start', async () => {
    const consoleSpy = jest.spyOn(console, 'error').mockImplementation(() => {});
    (login as jest.Mock).mockRejectedValue(new Error('popup blocked'));

    render(<LoggedOut onLogin={jest.fn()} />);
    fireEvent.click(screen.getByRole('button', { name: /sign in to dashboard/i }));

    await waitFor(() => expect(consoleSpy).toHaveBeenCalledWith('Login failed:', expect.any(Error)));
    consoleSpy.mockRestore();
  });

  it('navigates to the landing page when clicking Visit Landing Page', () => {
    const original = window.location;
    // @ts-expect-error - jsdom location isn't directly reassignable
    delete window.location;
    window.location = { ...original, href: '' } as Location;

    render(<LoggedOut onLogin={jest.fn()} />);
    fireEvent.click(screen.getByRole('button', { name: /visit landing page/i }));

    expect(window.location.href).toBe('https://shortas.com');
    window.location = original;
  });
});
