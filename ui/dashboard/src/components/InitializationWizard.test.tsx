import { render, screen, fireEvent, waitFor } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import InitializationWizard from './InitializationWizard';

jest.mock('../services/api', () => ({
  apiService: { domains: { listShared: () => Promise.resolve([{ name: 'shrt.as' }]) } },
}));

describe('skip domain', () => {
  it('toggles from its label text and disables the domain input', async () => {
    render(
      <MemoryRouter>
        <InitializationWizard onComplete={jest.fn()} />
      </MemoryRouter>
    );
    const box = await screen.findByRole('checkbox', { name: /use shrt\.as for now/ });
    const domain = screen.getByLabelText(/Domain Name/);
    expect(box).not.toBeChecked();
    expect(domain).toBeEnabled();

    fireEvent.click(screen.getByText(/You can add your own domain any time later/));
    expect(box).toBeChecked();
    await waitFor(() => expect(domain).toBeDisabled());
  });
});
