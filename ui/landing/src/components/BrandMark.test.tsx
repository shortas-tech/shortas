import { render } from '@testing-library/react';
import BrandMark from './BrandMark';

describe('BrandMark', () => {
  it('renders at the given size and is hidden from assistive technology', () => {
    const { container } = render(<BrandMark size={40} />);
    const svg = container.querySelector('svg');
    expect(svg).toHaveAttribute('width', '40');
    expect(svg).toHaveAttribute('height', '40');
    expect(svg).toHaveAttribute('aria-hidden', 'true');
  });

  it('draws the navy tile, the white "s" and the amber dot', () => {
    const { container } = render(<BrandMark />);
    expect(container.querySelector('rect[fill="#0f172a"]')).toBeInTheDocument();
    expect(container.querySelector('path[stroke="#ffffff"]')).toBeInTheDocument();
    expect(container.querySelector('circle[fill="#f59e0b"]')).toBeInTheDocument();
  });
});
