import { render, screen, fireEvent } from '@testing-library/react';

// `isDevelopment` is read once, when the module loads.
async function renderInMode(mode: string, onRetry = vi.fn()) {
  vi.resetModules();
  vi.stubEnv('MODE', mode);
  const { default: SignInUnavailable } = await import('./SignInUnavailable');
  return render(<SignInUnavailable error="keycloak could not be reached." onRetry={onRetry} />);
}

describe('SignInUnavailable', () => {
  afterEach(() => {
    vi.unstubAllEnvs();
  });

  it('tells customers what to do, without technical details', async () => {
    const { container } = await renderInMode('production');
    expect(screen.getByRole('heading', { name: 'Sign-in is unavailable' })).toBeInTheDocument();
    expect(screen.getByRole('link', { name: /contact support/i })).toHaveAttribute('href', expect.stringMatching(/^mailto:/));
    expect(container.textContent).not.toMatch(/keycloak|mock|REACT_APP|\.env/i);
  });

  it('shows developers the reason and the mock data setting', async () => {
    const { container } = await renderInMode('development');
    expect(container.textContent).toMatch(/keycloak could not be reached/);
    expect(container.textContent).toMatch(/REACT_APP_USE_MOCK_DATA=true/);
  });

  it('tries again', async () => {
    const onRetry = vi.fn();
    await renderInMode('production', onRetry);
    fireEvent.click(screen.getByRole('button', { name: /try again/i }));
    expect(onRetry).toHaveBeenCalledTimes(1);
  });
});
