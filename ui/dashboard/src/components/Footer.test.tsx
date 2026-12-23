import { render, screen } from '@testing-library/react';
import Footer from './Footer';

describe('Footer', () => {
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
});
