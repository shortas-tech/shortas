import { fireEvent, render, screen } from '@testing-library/react';
import RefreshButton from './RefreshButton';

describe('RefreshButton', () => {
  it('is an icon button named by its label', () => {
    const onClick = vi.fn();
    render(<RefreshButton onClick={onClick} label="Refresh analytics" />);
    const button = screen.getByRole('button', { name: 'Refresh analytics' });
    expect(button).toHaveAttribute('title', 'Refresh analytics');
    fireEvent.click(button);
    expect(onClick).toHaveBeenCalledTimes(1);
  });

  it('spins and is disabled while loading', () => {
    render(<RefreshButton onClick={vi.fn()} loading />);
    const button = screen.getByRole('button', { name: 'Refresh' });
    expect(button).toBeDisabled();
    expect(button).toHaveAttribute('aria-busy', 'true');
    expect(button.querySelector('svg')).toHaveClass('icon-spin');
  });
});
