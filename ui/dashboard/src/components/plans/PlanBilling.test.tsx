import type { Mock } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import PlanBilling from './PlanBilling';
import { apiService, BillingDto, SubscriptionSummaryDto } from '../../services/api';

vi.mock('../../services/api', () => ({
  apiService: { billing: { checkout: vi.fn(), portal: vi.fn() } },
}));

const checkout = apiService.billing.checkout as Mock;
const portal = apiService.billing.portal as Mock;

const assign = vi.fn();
const originalLocation = window.location;
beforeAll(() => {
  Object.defineProperty(window, 'location', { configurable: true, value: { ...originalLocation, assign } });
});
afterAll(() => {
  Object.defineProperty(window, 'location', { configurable: true, value: originalLocation });
});
beforeEach(() => { vi.clearAllMocks(); });

const sub = (overrides: Partial<SubscriptionSummaryDto> = {}): SubscriptionSummaryDto => ({
  status: 'active',
  plan_key: 'pro',
  gives_access: true,
  current_period_end: '2027-01-31T10:00:00Z',
  cancel_at_period_end: false,
  ...overrides,
});

const billing = (subscription: SubscriptionSummaryDto | null, purchasable = ['pro']): BillingDto => ({
  enabled: true,
  purchasable,
  subscription,
});

describe('PlanBilling', () => {
  it('shows no billing controls when billing is off', () => {
    render(<PlanBilling billing={{ enabled: false, purchasable: [], subscription: null }} planKey="free" />);
    expect(screen.queryByRole('button')).toBeNull();
    expect(screen.getByText(/made by an administrator/)).toBeInTheDocument();
  });

  it('treats a missing billing block as off', () => {
    render(<PlanBilling planKey="free" />);
    expect(screen.queryByRole('button')).toBeNull();
  });

  it('offers a Free user the upgrade and sends them to checkout', async () => {
    checkout.mockResolvedValue('https://polar.test/checkout');
    render(<PlanBilling billing={billing(null)} planKey="free" />);
    expect(screen.queryByRole('button', { name: 'Manage billing' })).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: 'Upgrade to Pro' }));
    await waitFor(() => expect(assign).toHaveBeenCalledWith('https://polar.test/checkout'));
    expect(checkout).toHaveBeenCalledWith('pro');
  });

  it('shows the renewal date and Manage billing for an active subscriber', async () => {
    portal.mockResolvedValue('https://polar.test/portal');
    render(<PlanBilling billing={billing(sub())} planKey="pro" />);
    expect(screen.getByTestId('plan-renewal')).toHaveTextContent('Pro renews on January 31, 2027.');
    expect(screen.queryByRole('button', { name: /Upgrade/ })).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: 'Manage billing' }));
    await waitFor(() => expect(assign).toHaveBeenCalledWith('https://polar.test/portal'));
  });

  it('treats a trial as a subscription, with its renewal date and no second upgrade', () => {
    render(<PlanBilling billing={billing(sub({ status: 'trialing' }))} planKey="pro" />);
    expect(screen.getByTestId('plan-renewal')).toHaveTextContent('Pro renews on January 31, 2027.');
    expect(screen.queryByRole('button', { name: /upgrade/i })).toBeNull();
    expect(screen.getByRole('button', { name: 'Manage billing' })).toBeInTheDocument();
  });

  it('shows the end date after cancelling', () => {
    render(<PlanBilling billing={billing(sub({ cancel_at_period_end: true }))} planKey="pro" />);
    expect(screen.getByTestId('plan-renewal')).toHaveTextContent('Pro ends on January 31, 2027. You keep it until then.');
    expect(screen.getByRole('button', { name: 'Manage billing' })).toBeInTheDocument();
  });

  it('prompts to update the payment method when past due', () => {
    render(<PlanBilling billing={billing(sub({ status: 'past_due' }))} planKey="pro" />);
    expect(screen.getByRole('alert')).toHaveTextContent('Your last payment failed. Update your payment method to keep Pro.');
    expect(screen.getByRole('button', { name: 'Update payment method' })).toBeInTheDocument();
    expect(screen.queryByTestId('plan-renewal')).toBeNull();
  });

  it('offers the upgrade again, and the portal for invoices, after a subscription ended', () => {
    render(<PlanBilling billing={billing(sub({ status: 'canceled', gives_access: false }))} planKey="free" />);
    expect(screen.getByRole('button', { name: 'Upgrade to Pro' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Manage billing' })).toBeInTheDocument();
  });

  describe('with Pro and Agency', () => {
    const both = ['pro', 'agency'];
    const upgrades = () => screen.queryAllByRole('button', { name: /^Upgrade/ }).map((b) => b.textContent);

    it('offers a Free user both, the cheapest first, each with a checkout', async () => {
      checkout.mockResolvedValue('https://polar.test/checkout');
      render(<PlanBilling billing={billing(null, both)} planKey="free" />);
      expect(upgrades()).toEqual(['Upgrade to Pro', 'Upgrade to Agency']);
      fireEvent.click(screen.getByRole('button', { name: 'Upgrade to Agency' }));
      await waitFor(() => expect(assign).toHaveBeenCalledWith('https://polar.test/checkout'));
      expect(checkout).toHaveBeenCalledWith('agency');
    });

    it('sends a Pro subscriber to the portal for Agency, never to a checkout', async () => {
      portal.mockResolvedValue('https://polar.test/portal');
      render(<PlanBilling billing={billing(sub(), both)} planKey="pro" />);
      expect(upgrades()).toEqual(['Upgrade to Agency']);
      fireEvent.click(screen.getByRole('button', { name: 'Upgrade to Agency' }));
      await waitFor(() => expect(assign).toHaveBeenCalledWith('https://polar.test/portal'));
      expect(checkout).not.toHaveBeenCalled();
    });

    it('offers an Agency subscriber no upgrade, only their billing', () => {
      render(<PlanBilling billing={billing(sub({ plan_key: 'agency' }), both)} planKey="agency" />);
      expect(upgrades()).toEqual([]);
      expect(screen.getByRole('button', { name: 'Manage billing' })).toBeInTheDocument();
    });

    it('offers no upgrade while a payment is past due', () => {
      render(<PlanBilling billing={billing(sub({ status: 'past_due' }), both)} planKey="pro" />);
      expect(upgrades()).toEqual([]);
      expect(screen.getByRole('button', { name: 'Update payment method' })).toBeInTheDocument();
    });

    it('offers someone an administrator put on Pro a checkout for Agency', async () => {
      checkout.mockResolvedValue('https://polar.test/checkout');
      render(<PlanBilling billing={billing(null, both)} planKey="pro" />);
      expect(upgrades()).toEqual(['Upgrade to Agency']);
      fireEvent.click(screen.getByRole('button', { name: 'Upgrade to Agency' }));
      await waitFor(() => expect(checkout).toHaveBeenCalledWith('agency'));
    });
  });

  it('shows the error and reloads the plan when checkout is refused as already subscribed', async () => {
    checkout.mockRejectedValue({ response: { status: 409, data: { message: 'You already have a subscription' } } });
    const onStale = vi.fn();
    render(<PlanBilling billing={billing(null)} planKey="free" onStale={onStale} />);
    fireEvent.click(screen.getByRole('button', { name: 'Upgrade to Pro' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('You already have a subscription');
    expect(onStale).toHaveBeenCalled();
    expect(assign).not.toHaveBeenCalled();
    expect(screen.getByRole('button', { name: 'Upgrade to Pro' })).not.toBeDisabled();
  });
});
