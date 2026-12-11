import { render, screen } from '@testing-library/react';
import Features from './Features';

describe('Features', () => {
  it('renders the five features', () => {
    render(<Features />);
    const titles = screen.getAllByRole('heading', { level: 3 }).map((h) => h.textContent);
    expect(titles).toEqual([
      'One link, the right page',
      'Your own domains',
      'QR codes in your brand',
      'Click analytics',
      'Link checks',
    ]);
  });

  it('says what routing and QR codes can do', () => {
    const { container } = render(<Features />);
    expect(container).toHaveTextContent(/by country, language, device or day, or split traffic by percentage/i);
    expect(container).toHaveTextContent(/colors and dot style, add your logo/i);
  });

  it('names neither the technology nor the provider of link checks', () => {
    const { container } = render(<Features />);
    expect(container).toHaveTextContent(/known threats/i);
    expect(container).not.toHaveTextContent(/rust|clickhouse|google/i);
  });

  it('is anchored at #features for the header nav link to target', () => {
    const { container } = render(<Features />);
    expect(container.querySelector('section#features')).not.toBeNull();
  });
});
