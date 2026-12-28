import { render, screen } from '@testing-library/react';
import Footer from './Footer';

describe('Footer', () => {
  beforeEach(() => { window.__APP_ENV__ = { REACT_APP_LANDING_URL: 'https://example.com/' }; });
  afterEach(() => { delete window.__APP_ENV__; });

  it('renders the current year in the copyright line', () => {
    render(<Footer />);
    const year = new Date().getFullYear().toString();
    expect(screen.getByText(`© ${year} Shortas`)).toBeInTheDocument();
  });

  it('links to Terms and Privacy, and not to GitHub', () => {
    render(<Footer />);
    expect(screen.getAllByRole('link').map((link) => link.textContent)).toEqual(['Terms', 'Privacy']);
    expect(document.querySelector('a[href*="github"]')).not.toBeInTheDocument();
  });

  it('opens the published policies in a new tab', () => {
    render(<Footer />);
    expect(screen.getByRole('link', { name: 'Terms' })).toHaveAttribute('href', 'https://example.com/terms/');
    expect(screen.getByRole('link', { name: 'Privacy' })).toHaveAttribute('href', 'https://example.com/privacy/');
    screen.getAllByRole('link').forEach((link) => expect(link).toHaveAttribute('target', '_blank'));
  });

  it('has only the copyright line without a landing site', () => {
    window.__APP_ENV__ = { REACT_APP_LANDING_URL: '' };
    render(<Footer />);
    expect(screen.queryAllByRole('link')).toEqual([]);
    expect(screen.getByText(/Shortas/)).toBeInTheDocument();
  });
});
