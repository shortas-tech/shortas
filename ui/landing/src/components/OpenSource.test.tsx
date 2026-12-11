import { render, screen } from '@testing-library/react';
import OpenSource from './OpenSource';

describe('OpenSource', () => {
  it('says the open-source edition is MIT licensed, free to self-host, and has fewer features', () => {
    render(<OpenSource />);
    const text = screen.getByText(/the open-source edition of shortas is free to run on your own servers, under the mit license/i);
    expect(text).toHaveTextContent(/newer features, such as ai assistants, are only in the hosted service/i);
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
