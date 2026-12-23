import { render, screen } from '@testing-library/react';
import Footer from './Footer';

describe('Footer', () => {
  afterEach(() => {
    delete window.__APP_ENV__;
  });

  it('renders the current year in the copyright line', () => {
    render(<Footer />);
    const year = new Date().getFullYear().toString();
    expect(screen.getByText(new RegExp(`© ${year} Shortas`))).toBeInTheDocument();
  });

  it('shows the brand mark and "shortas." in a heading named "Shortas"', () => {
    render(<Footer />);
    const brand = screen.getByRole('heading', { name: 'Shortas' });
    expect(brand.querySelector('svg[aria-hidden="true"]')).toBeInTheDocument();
    expect(brand).toHaveTextContent('shortas.');
  });

  it('groups links by product, contact and documentation', () => {
    render(<Footer />);
    ['Product', 'Contact', 'Documentation'].forEach((name) =>
      expect(screen.getByRole('heading', { name })).toBeInTheDocument()
    );
  });

  it('shows the configured sales address as an email link', () => {
    window.__APP_ENV__ = { REACT_APP_SALES_EMAIL: 'hello@example.com' };
    render(<Footer />);
    expect(screen.getByRole('link', { name: 'hello@example.com' })).toHaveAttribute('href', 'mailto:hello@example.com');
  });
});
