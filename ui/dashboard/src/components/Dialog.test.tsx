import React, { useState } from 'react';
import { render, screen, fireEvent } from '@testing-library/react';
import Dialog from './Dialog';

const Page: React.FC<{ busy?: boolean }> = ({ busy }) => {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button onClick={() => setOpen(true)}>Open</button>
      {open && (
        <Dialog title="Rename" busy={busy} onClose={() => setOpen(false)} footer={<button>Save</button>}>
          <p>Body</p>
        </Dialog>
      )}
    </>
  );
};

const open = (props = {}) => {
  render(<Page {...props} />);
  screen.getByText('Open').focus();
  fireEvent.click(screen.getByText('Open'));
  return screen.getByRole('dialog', { name: 'Rename' });
};

it('takes the focus and gives it back when Escape closes it', () => {
  expect(open()).toHaveFocus();
  fireEvent.keyDown(document.body, { key: 'Escape' });
  expect(screen.queryByRole('dialog')).toBeNull();
  expect(screen.getByText('Open')).toHaveFocus();
});

it('keeps Tab inside', () => {
  open();
  const close = screen.getByRole('button', { name: 'Close dialog' });
  const save = screen.getByText('Save');
  save.focus();
  fireEvent.keyDown(save, { key: 'Tab' });
  expect(close).toHaveFocus();
  fireEvent.keyDown(close, { key: 'Tab', shiftKey: true });
  expect(save).toHaveFocus();
});

it('stays open while busy', () => {
  open({ busy: true });
  fireEvent.keyDown(document.body, { key: 'Escape' });
  fireEvent.click(screen.getByRole('button', { name: 'Close dialog' }));
  expect(screen.getByRole('dialog')).toBeInTheDocument();
});
