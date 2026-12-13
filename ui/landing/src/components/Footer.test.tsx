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

  it('groups links by product, contact, documentation and open source', () => {
    render(<Footer />);
    ['Product', 'Contact', 'Documentation', 'Open source'].forEach((name) =>
      expect(screen.getByRole('heading', { name })).toBeInTheDocument()
    );
  });

  it('shows the configured sales address as an email link', () => {
    window.__APP_ENV__ = { REACT_APP_SALES_EMAIL: 'hello@example.com' };
    render(<Footer />);
    expect(screen.getByRole('link', { name: 'hello@example.com' })).toHaveAttribute('href', 'mailto:hello@example.com');
  });

  it('links to the public repository, but not to Discussions', () => {
    render(<Footer />);
    const source = screen.getByRole('link', { name: /source code/i });
    expect(source).toHaveAttribute('href', 'https://github.com/FlyingCow/shortas');
    expect(source).toHaveAttribute('target', '_blank');
    expect(source).toHaveAttribute('rel', 'noopener noreferrer');
    expect(screen.queryByRole('link', { name: /discussions/i })).toBeNull();
  });
});
