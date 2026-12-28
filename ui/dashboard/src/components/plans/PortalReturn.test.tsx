import type { Mock } from 'vitest';
import { act, render, waitFor } from '@testing-library/react';
import { MemoryRouter, useLocation } from 'react-router-dom';
import PortalReturn from './PortalReturn';
import { apiService } from '../../services/api';

vi.mock('../../services/api', () => ({ apiService: { plans: { mine: vi.fn() } } }));
const mine = apiService.plans.mine as Mock;

let search = '';
let hash = '';
const Where = () => {
  ({ search, hash } = useLocation());
  return null;
};
const onSynced = vi.fn();
const renderAt = (url: string) =>
  render(
    <MemoryRouter initialEntries={[url]}>
      <PortalReturn onSynced={onSynced} />
      <Where />
    </MemoryRouter>
  );

beforeEach(() => { vi.clearAllMocks(); });

describe('PortalReturn', () => {
  it('re-reads the subscription once and reloads the plan', async () => {
    vi.useFakeTimers();
    mine.mockResolvedValue({});
    renderAt('/settings?billing=return#plan');
    await act(async () => {
      vi.advanceTimersByTime(120_000);
    });
    vi.useRealTimers();
    expect(mine).toHaveBeenCalledTimes(1);
    expect(mine).toHaveBeenCalledWith({ sync: true });
    expect(onSynced).toHaveBeenCalledTimes(1);
    expect(search).toBe('');
    expect(hash).toBe('#plan');
  });

  it('does nothing on a normal visit', () => {
    renderAt('/settings');
    expect(mine).not.toHaveBeenCalled();
  });

  it('leaves the plan as it is when the sync fails', async () => {
    mine.mockRejectedValue(new Error('down'));
    renderAt('/settings?billing=return');
    await waitFor(() => expect(search).toBe(''));
    expect(onSynced).not.toHaveBeenCalled();
  });
});
