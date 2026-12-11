import { render, screen } from '@testing-library/react';
import OpenSource from './OpenSource';

describe('OpenSource', () => {
  it('says the code is MIT licensed and free to self-host', () => {
    render(<OpenSource />);
    expect(screen.getByRole('heading', { name: 'Never locked in' })).toBeInTheDocument();
    expect(screen.getByText(/open source under the mit license/i)).toHaveTextContent(/on your own servers for free/i);
  });

  it('links to the public repository and the self-hosting guide', () => {
    render(<OpenSource />);
    const source = screen.getByRole('link', { name: /view source code/i });
    expect(source).toHaveAttribute('href', 'https://github.com/FlyingCow/shortas');
    expect(source).toHaveAttribute('rel', 'noopener noreferrer');
    expect(screen.getByRole('link', { name: /self-hosting guide/i })).toHaveAttribute(
      'href',
      'https://shortas.work/deployment/'
    );
  });

  it('is anchored at #open-source for the pricing link to target', () => {
    const { container } = render(<OpenSource />);
    expect(container.querySelector('section#open-source')).not.toBeNull();
  });
});
