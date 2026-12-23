import { fireEvent, render, screen } from '@testing-library/react';
import ActionsMenu from './ActionsMenu';

describe('ActionsMenu', () => {
  const open = () => {
    render(<ActionsMenu name="promo" groups={[{ actions: [{ key: 'a', label: 'Edit', onSelect: jest.fn() }, { key: 'b', label: 'Delete', danger: true, onSelect: jest.fn() }] }]} />);
    const button = screen.getByRole('button', { name: 'Actions for promo' });
    fireEvent.click(button);
    return button;
  };

  it('stays open and keeps the focused action while the page scrolls', () => {
    open();
    fireEvent.keyDown(screen.getByRole('menu'), { key: 'ArrowDown' });
    expect(screen.getByRole('menuitem', { name: 'Delete' })).toHaveFocus();
    fireEvent.scroll(window);
    expect(screen.getByRole('menuitem', { name: 'Delete' })).toHaveFocus();
  });

  it('closes on Escape and returns the focus to its button', () => {
    const button = open();
    fireEvent.keyDown(screen.getByRole('menu'), { key: 'Escape' });
    expect(screen.queryByRole('menu')).not.toBeInTheDocument();
    expect(button).toHaveFocus();
  });
});
