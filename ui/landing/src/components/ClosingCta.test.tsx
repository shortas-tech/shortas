import { render, screen } from '@testing-library/react';
import ClosingCta from './ClosingCta';

describe('ClosingCta', () => {
  afterEach(() => {
    delete window.__APP_ENV__;
  });

  it('offers to start free or contact sales at the configured addresses', () => {
    window.__APP_ENV__ = {
      REACT_APP_DASHBOARD_URL: 'https://app.example.com',
      REACT_APP_SALES_EMAIL: 'hello@example.com',
    };
    render(<ClosingCta />);
    expect(screen.getByRole('link', { name: 'Start free' })).toHaveAttribute('href', 'https://app.example.com/signup');
    expect(screen.getByRole('link', { name: 'Contact sales' })).toHaveAttribute('href', 'mailto:hello@example.com');
  });
});
