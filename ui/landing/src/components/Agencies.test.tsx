import { fireEvent, render, screen } from '@testing-library/react';
import Agencies from './Agencies';
import { mockNarrow } from '../testUtils';

describe('Agencies', () => {
  it('is anchored at #agencies for the header nav link to target', () => {
    const { container } = render(<Agencies />);
    expect(container.querySelector('section#agencies')).not.toBeNull();
  });

  it('covers separate workspaces, client domains and roles', () => {
    const { container } = render(<Agencies />);
    expect(screen.getByRole('heading', { name: /a workspace for each client/i })).toBeInTheDocument();
    expect(container).toHaveTextContent(/keep every client’s links and analytics apart/i);
    expect(screen.getByRole('heading', { name: /links on the client’s own domain/i })).toBeInTheDocument();
    expect(container).toHaveTextContent(/teammates as admins who manage links, and clients as members who can only view/i);
  });

  it('names the Agency plan and leads to pricing', () => {
    const { container } = render(<Agencies />);
    expect(container).toHaveTextContent(/the agency plan includes 50 workspaces and 50 custom domains/i);
    expect(screen.getByRole('link', { name: 'See pricing' })).toHaveAttribute('href', '#pricing');
  });

  it('switches client workspaces in the interactive preview', () => {
    render(<Agencies />);
    expect(screen.getByText('henrik@nordicroast.example')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: /velvet studio/i }));
    expect(screen.getByText('claire@velvetstudio.example')).toBeInTheDocument();
  });

  it('shows members or workspaces, not both, on phones', () => {
    const media = mockNarrow(true);
    const { unmount } = render(<Agencies />);
    expect(screen.getByText('henrik@nordicroast.example')).toBeInTheDocument();
    expect(screen.queryByText(/seasonal lookbook/i)).toBeNull();

    fireEvent.click(screen.getByRole('button', { name: 'Kite Athletics' }));
    expect(screen.getByText('nina@kite.example')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: 'Workspaces (3)' }));
    expect(screen.getByText(/seasonal lookbook/i)).toBeInTheDocument();
    expect(screen.queryByText('nina@kite.example')).toBeNull();
    unmount();
    media.restore();
  });
});
