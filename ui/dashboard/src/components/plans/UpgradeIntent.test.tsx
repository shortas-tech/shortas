import type { Mock } from 'vitest';
import { render, waitFor } from '@testing-library/react';
import { MemoryRouter, Route, Routes, useLocation } from 'react-router-dom';
import UpgradeIntent from './UpgradeIntent';
import { apiService } from '../../services/api';
import { captureUpgradeIntent, peekUpgradeIntent } from '../../utils/upgradeIntent';

vi.mock('../../services/api', () => ({ apiService: { billing: { checkout: vi.fn() } } }));
let mockPlan: any = null;
vi.mock('../../contexts/WorkspaceContext', () => ({ useWorkspace: () => ({ plan: mockPlan }) }));
const mockShowToast = vi.fn();
vi.mock('../../contexts/AlertContext', () => ({ useAlert: () => ({ showToast: mockShowToast }) }));

const checkout = apiService.billing.checkout as Mock;
const assign = vi.fn();
const originalLocation = window.location;
beforeAll(() => {
  Object.defineProperty(window, 'location', { configurable: true, value: { ...originalLocation, assign } });
});
afterAll(() => {
  Object.defineProperty(window, 'location', { configurable: true, value: originalLocation });
});

let path = '';
const Where = () => {
  const l = useLocation();
  path = l.pathname + l.hash;
  return null;
};

function renderWith(plan: any) {
  mockPlan = plan;
  render(
    <MemoryRouter initialEntries={['/dashboard']}>
      <UpgradeIntent />
      <Routes>
        <Route path="*" element={<Where />} />
      </Routes>
    </MemoryRouter>
  );
}

const planWith = (billing: any, key = 'free') => ({ plan: { key }, billing });
const enabled = (subscription: any = null) => ({ enabled: true, purchasable: ['pro', 'agency'], subscription });

beforeEach(() => {
  vi.clearAllMocks();
  sessionStorage.clear();
  captureUpgradeIntent('?upgrade=pro');
});

describe('UpgradeIntent', () => {
  it('starts checkout for the wanted plan once the plan is loaded', async () => {
    checkout.mockResolvedValue('https://polar.test/checkout');
    renderWith(planWith(enabled()));
    await waitFor(() => expect(assign).toHaveBeenCalledWith('https://polar.test/checkout'));
    expect(checkout).toHaveBeenCalledWith('pro');
    expect(peekUpgradeIntent()).toBeNull();
  });

  it('waits for the plan before acting', () => {
    renderWith(null);
    expect(checkout).not.toHaveBeenCalled();
    expect(peekUpgradeIntent()).toBe('pro');
  });

  it('shows the plan card instead when already subscribed', async () => {
    renderWith(planWith(enabled({ status: 'active', gives_access: true, plan_key: 'pro' }), 'pro'));
    await waitFor(() => expect(path).toBe('/settings#plan'));
    expect(checkout).not.toHaveBeenCalled();
  });

  it('starts checkout for Agency', async () => {
    captureUpgradeIntent('?upgrade=agency');
    checkout.mockResolvedValue('https://polar.test/checkout');
    renderWith(planWith(enabled()));
    await waitFor(() => expect(checkout).toHaveBeenCalledWith('agency'));
  });

  it('shows a Pro subscriber who wants Agency the plan card, without a checkout', async () => {
    captureUpgradeIntent('?upgrade=agency');
    renderWith(planWith(enabled({ status: 'active', gives_access: true, plan_key: 'pro' }), 'pro'));
    await waitFor(() => expect(path).toBe('/settings#plan'));
    expect(checkout).not.toHaveBeenCalled();
  });

  it('goes to the plan card without an error on a 409', async () => {
    checkout.mockRejectedValue({ response: { status: 409 } });
    renderWith(planWith(enabled()));
    await waitFor(() => expect(path).toBe('/settings#plan'));
    expect(mockShowToast).not.toHaveBeenCalled();
    expect(assign).not.toHaveBeenCalled();
  });

  it('goes to the plan card with an error when checkout fails', async () => {
    checkout.mockRejectedValue({ response: { status: 502 } });
    renderWith(planWith(enabled()));
    await waitFor(() => expect(mockShowToast).toHaveBeenCalledWith(expect.stringContaining('could not be started'), 'error'));
    expect(path).toBe('/settings#plan');
  });

  it('is ignored, and dropped, when billing is off', () => {
    renderWith(planWith({ enabled: false, purchasable: [], subscription: null }));
    expect(checkout).not.toHaveBeenCalled();
    expect(path).toBe('/dashboard');
    expect(peekUpgradeIntent()).toBeNull();
  });

  it('is ignored for a plan that cannot be bought', () => {
    sessionStorage.clear();
    captureUpgradeIntent('?upgrade=enterprise');
    renderWith(planWith(enabled()));
    expect(checkout).not.toHaveBeenCalled();
    expect(path).toBe('/dashboard');
  });

  it('does nothing without an intent', () => {
    sessionStorage.clear();
    renderWith(planWith(enabled()));
    expect(checkout).not.toHaveBeenCalled();
  });
});
