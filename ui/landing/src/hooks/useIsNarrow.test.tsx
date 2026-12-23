import { render, screen } from '@testing-library/react';
import useIsNarrow from './useIsNarrow';
import { mockNarrow } from '../testUtils';

const Probe = () => <p>{useIsNarrow() ? 'narrow' : 'wide'}</p>;

describe('useIsNarrow', () => {
  it('counts as wide without matchMedia', () => {
    render(<Probe />);
    expect(screen.getByText('wide')).toBeInTheDocument();
  });

  it('follows the width of the page', () => {
    const media = mockNarrow(true);
    const { unmount } = render(<Probe />);
    expect(screen.getByText('narrow')).toBeInTheDocument();
    media.setNarrow(false);
    expect(screen.getByText('wide')).toBeInTheDocument();
    unmount();
    media.restore();
  });
});
