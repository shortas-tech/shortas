import { render, screen, fireEvent } from '@testing-library/react';
import Header from './Header';

const SECTIONS = [
  ['Conversions', '#conversions'],
  ['Agencies', '#agencies'],
  ['Features', '#features'],
  ['Pricing', '#pricing'],
  ['FAQ', '#faq'],
];

describe('Header', () => {
  afterEach(() => {
    delete window.__APP_ENV__;
  });

  it('renders the logo, section links and documentation link', () => {
    window.__APP_ENV__ = { REACT_APP_DOCS_URL: 'https://docs.example.com' };
    render(<Header />);
    expect(screen.getByRole('link', { name: 'Shortas' })).toHaveAttribute('href', '#top');
    SECTIONS.forEach(([name, href]) => {
      expect(screen.getByRole('link', { name })).toHaveAttribute('href', href);
    });
    expect(screen.getByRole('link', { name: 'Docs' })).toHaveAttribute('href', 'https://docs.example.com/');
  });

  it('has no documentation link without a configured guide', () => {
    render(<Header />);
    expect(screen.queryByRole('link', { name: 'Docs' })).toBeNull();
  });

  it('shows the brand mark and the "shortas." wordmark, named once as "Shortas"', () => {
    render(<Header />);
    const logo = screen.getByRole('link', { name: 'Shortas' });
    expect(logo.querySelector('svg[aria-hidden="true"]')).toBeInTheDocument();
    expect(logo).toHaveTextContent('shortas.');
  });

  it('sends "Start free" to the dashboard, outside the mobile menu', () => {
    window.__APP_ENV__ = { REACT_APP_DASHBOARD_URL: 'https://app.example.com' };
    render(<Header />);
    const start = screen.getByRole('link', { name: 'Start free' });
    expect(start).toHaveAttribute('href', 'https://app.example.com');
    expect(screen.getByRole('navigation')).not.toContainElement(start);
  });

  it('toggles the mobile menu open and closed', () => {
    render(<Header />);
    const toggle = screen.getByRole('button', { name: /toggle menu/i });
    expect(toggle).toHaveAttribute('aria-expanded', 'false');

    fireEvent.click(toggle);
    expect(toggle).toHaveAttribute('aria-expanded', 'true');

    fireEvent.click(toggle);
    expect(toggle).toHaveAttribute('aria-expanded', 'false');
  });

  it.each(SECTIONS)('closes the mobile menu when %s is clicked', (name) => {
    render(<Header />);
    const toggle = screen.getByRole('button', { name: /toggle menu/i });
    fireEvent.click(toggle);
    expect(toggle).toHaveAttribute('aria-expanded', 'true');

    fireEvent.click(screen.getByRole('link', { name }));
    expect(toggle).toHaveAttribute('aria-expanded', 'false');
  });
});
