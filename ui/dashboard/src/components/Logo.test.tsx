import { render } from '@testing-library/react';
import Logo from './Logo';

describe('Logo', () => {
  it('defaults to size 24 and is hidden from assistive technology', () => {
    const { container } = render(<Logo />);
    const svg = container.querySelector('svg');
    expect(svg).toHaveAttribute('width', '24');
    expect(svg).toHaveAttribute('height', '24');
    expect(svg).toHaveAttribute('aria-hidden', 'true');
  });

  it('applies a custom size and className', () => {
    const { container } = render(<Logo size={48} className="my-logo" />);
    const svg = container.querySelector('svg');
    expect(svg).toHaveAttribute('width', '48');
    expect(svg).toHaveAttribute('height', '48');
    expect(svg).toHaveClass('my-logo');
  });

  it('draws the Shortas mark in brand colours, not the lightning bolt', () => {
    const { container } = render(<Logo />);
    expect(container.querySelector('rect[fill="#0f172a"]')).toBeInTheDocument();
    expect(container.querySelector('path[stroke="#ffffff"]')).toBeInTheDocument();
    expect(container.querySelector('circle[fill="#f59e0b"]')).toBeInTheDocument();
    expect(container.querySelector('polygon')).not.toBeInTheDocument();
  });
});
