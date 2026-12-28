import { render, screen } from '@testing-library/react';

// `isDevelopment`/`useMockData` are read once, when the module loads, so each
// scenario needs a fresh module graph.
async function renderBannerWithEnv(mode: string, useMockData?: string) {
  vi.resetModules();
  vi.stubEnv('MODE', mode);
  vi.stubEnv('REACT_APP_USE_MOCK_DATA', useMockData);
  const { default: DevelopmentBanner } = await import('./DevelopmentBanner');
  return render(<DevelopmentBanner />);
}

describe('DevelopmentBanner', () => {
  afterEach(() => {
    vi.unstubAllEnvs();
  });

  it('renders nothing outside development mode', async () => {
    await renderBannerWithEnv('production');
    expect(screen.queryByText('Development Mode')).not.toBeInTheDocument();
  });

  it('shows the banner in development without the mock-data hint when mock data is off', async () => {
    await renderBannerWithEnv('development', 'false');
    expect(screen.getByText('Development Mode')).toBeInTheDocument();
    expect(screen.queryByText(/Using mock data/)).not.toBeInTheDocument();
    expect(screen.queryByText(/REACT_APP_USE_MOCK_DATA=false/)).not.toBeInTheDocument();
  });

  it('shows the mock-data hint when mock data is enabled', async () => {
    await renderBannerWithEnv('development', 'true');
    expect(screen.getByText('Development Mode')).toBeInTheDocument();
    expect(screen.getByText(/Using mock data/)).toBeInTheDocument();
    expect(screen.getByText(/REACT_APP_USE_MOCK_DATA=false/)).toBeInTheDocument();
  });
});
