import type { Mock, Mocked } from 'vitest';
import { act, render, screen, fireEvent, waitFor, within } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import Domains from './Domains';
import { apiService } from '../services/api';

vi.mock('../services/api', () => ({
  apiService: {
    domains: { list: vi.fn(), delete: vi.fn(), listConversions: vi.fn(), getDnsConfig: vi.fn() },
    plans: { swapDomain: vi.fn() },
  },
}));
let mockPlan: any = null;
const mockRefreshEntitlements = vi.fn();
vi.mock('../contexts/WorkspaceContext', () => ({
  useWorkspace: () => ({ entitlements: null, plan: mockPlan, refreshEntitlements: mockRefreshEntitlements }),
}));
const mockShowConfirm = vi.fn();
vi.mock('../contexts/AlertContext', () => ({
  useAlert: () => ({ showToast: vi.fn(), showConfirm: mockShowConfirm }),
}));

const api = apiService.domains as Mocked<typeof apiService.domains>;

async function remove(confirmed: boolean) {
  mockShowConfirm.mockResolvedValue(confirmed);
  render(<Domains />);
  await screen.findByText('go.example.com');
  fireEvent.click(screen.getByRole('button', { name: 'Actions for go.example.com' }));
  const items = screen.getAllByRole('menuitem');
  expect(items[items.length - 1]).toHaveTextContent('Delete domain');
  fireEvent.click(items[items.length - 1]);
  await waitFor(() => expect(mockShowConfirm).toHaveBeenCalled());
  return mockShowConfirm.mock.calls[0][0];
}

describe('removing a domain', () => {
  beforeEach(() => {
    vi.resetAllMocks();
    mockPlan = null;
    api.list.mockResolvedValue({
      data: [{ id: 'd1', name: 'go.example.com', owner_id: 'u', verification_status: 'Verified', verification_reason: '' }],
      pagination: { page: 1, page_size: 100, total_count: 1, total_pages: 1 },
    });
  });

  it('lists affected conversions and keeps the domain when declined', async () => {
    api.listConversions.mockResolvedValue([{ name: 'Purchase' }, { name: 'Signup' }] as any);
    expect(await remove(false)).toContain('These conversions will stop receiving events: Purchase, Signup.');
    expect(api.listConversions).toHaveBeenCalledWith('d1');
    expect(api.delete).not.toHaveBeenCalled();
  });

  it('does not mention conversions when there are none', async () => {
    api.listConversions.mockResolvedValue([]);
    expect(await remove(true)).not.toContain('onversions');
    await waitFor(() => expect(api.delete).toHaveBeenCalledWith('d1'));
  });

  it('says so when they cannot be checked', async () => {
    vi.spyOn(console, 'error').mockImplementation(() => {});
    api.listConversions.mockRejectedValue(new Error('x'));
    expect(await remove(false)).toContain('could not be checked');
  });
});

describe('DNS instructions', () => {
  const VALUE = 'shortas-verify=0123456789abcdef0123456789abcdef';
  const writeText = vi.fn();

  function listDomains(domains: object[]) {
    api.list.mockResolvedValue({
      data: domains,
      pagination: { page: 1, page_size: 100, total_count: domains.length, total_pages: 1 },
    } as any);
  }

  const domain = (extra: object = {}) => ({
    id: 'd1', name: 'go.example.com', owner_id: 'u', verification_status: 'Pending', verification_reason: 'not_checked', ...extra,
  });

  /** The TXT record of an unverified domain, whose instructions are open. */
  async function txtRecord() {
    render(<Domains />);
    await screen.findByText('go.example.com');
    return within(await screen.findByTestId('dns-txt'));
  }

  beforeEach(() => {
    vi.resetAllMocks();
    mockPlan = null;
    Object.assign(navigator, { clipboard: { writeText } });
    api.getDnsConfig.mockResolvedValue({
      txt_record_name: '_shortas-domain-challenge', allowed_ipv4: ['203.0.113.10'], allowed_ipv6: [],
    });
  });

  it('shows and copies the stored challenge value, not the domain ID', async () => {
    listDomains([domain({ txt_challenge_value: VALUE })]);
    const txt = await txtRecord();

    expect(txt.getByText('_shortas-domain-challenge.go.example.com')).toBeInTheDocument();
    expect(txt.getByText(VALUE)).toBeInTheDocument();
    expect(txt.getByText(/proves you own the domain/)).toBeInTheDocument();
    expect(txt.queryByText('d1')).not.toBeInTheDocument();

    const [copyName, copyValue] = txt.getAllByTitle('Copy');
    fireEvent.click(copyName);
    expect(writeText).toHaveBeenLastCalledWith('_shortas-domain-challenge.go.example.com');
    fireEvent.click(copyValue);
    expect(writeText).toHaveBeenLastCalledWith(VALUE);
  });

  it('asks to re-add a domain that has no challenge value', async () => {
    listDomains([domain()]);
    const txt = await txtRecord();

    expect(txt.getByText('Remove and re-add this domain to get its verification record')).toBeInTheDocument();
    // Only the record name can be copied; never the domain ID.
    expect(txt.getAllByTitle('Copy')).toHaveLength(1);
    expect(txt.queryByText('d1')).not.toBeInTheDocument();
  });

  it('shows no DNS instructions for a shared domain', async () => {
    listDomains([domain({ is_shared: true, verification_status: 'Verified', verification_reason: 'shared_domain' })]);
    render(<Domains />);
    await screen.findByText('go.example.com');

    expect(screen.queryByText('DNS Configuration Instructions')).not.toBeInTheDocument();
  });

  it('starts closed for a verified domain and open for the others', async () => {
    listDomains([
      domain({ verification_status: 'Verified' }),
      domain({ id: 'd2', name: 'two.example.com', txt_challenge_value: VALUE }),
      domain({ id: 'd3', name: 'three.example.com', verification_status: 'Failed', verification_reason: 'a_record_invalid' }),
    ]);
    render(<Domains />);
    expect(await screen.findAllByTestId('dns-txt')).toHaveLength(2);
    expect(api.getDnsConfig).toHaveBeenCalledTimes(1);
    expect(screen.getByText('Domain points to another address')).toBeInTheDocument();
    const [verified, pending] = screen.getAllByRole('button', { name: 'DNS Configuration Instructions' });
    expect(verified).toHaveAttribute('aria-expanded', 'false');
    expect(pending).toHaveAttribute('aria-expanded', 'true');

    fireEvent.click(verified);
    fireEvent.click(pending);
    expect(screen.getByRole('table', { name: 'DNS records for go.example.com' })).toBeInTheDocument();
    expect(screen.queryByRole('table', { name: 'DNS records for two.example.com' })).toBeNull();
  });

  it('copies an A record', async () => {
    listDomains([domain()]);
    render(<Domains />);
    fireEvent.click(await screen.findByRole('button', { name: 'Copy A record value' }));
    expect(writeText).toHaveBeenLastCalledWith('203.0.113.10');
  });

  it('recommends a CNAME, and an A record only for some root domains', async () => {
    api.getDnsConfig.mockResolvedValue({
      txt_record_name: '_c', allowed_ipv4: ['203.0.113.10'], allowed_ipv6: [], target_name: 'links.example.net',
    });
    listDomains([domain()]);
    render(<Domains />);
    const cname = within(await screen.findByTestId('dns-cname'));
    expect(cname.getByText('go.example.com')).toBeInTheDocument();
    fireEvent.click(cname.getByRole('button', { name: 'Copy CNAME record value' }));
    expect(writeText).toHaveBeenLastCalledWith('links.example.net');

    expect(screen.getByText(/ALIAS/).closest('p')).toHaveTextContent(/Only if it offers none of them, create an A record with this address\./);
    expect(within(screen.getByRole('table')).queryByText('203.0.113.10')).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: 'Copy A record value' }));
    expect(writeText).toHaveBeenLastCalledWith('203.0.113.10');
  });

  it('mentions no CNAME without a target name', async () => {
    listDomains([domain()]);
    render(<Domains />);
    expect(within(await screen.findByTestId('dns-a')).getByText('go.example.com')).toBeInTheDocument();
    expect(screen.queryByText(/CNAME/)).toBeNull();
  });

  it('explains the shared_domain reason', async () => {
    listDomains([domain({ verification_status: 'Failed', verification_reason: 'shared_domain' })]);
    render(<Domains />);
    expect(await screen.findByText('Shared domain')).toBeInTheDocument();
  });
});

const plan = (customDomains: number | null, used: number) => ({
  plan: { key: 'free' },
  entitlements: { plan_key: 'free', values: { conversions: false, custom_domains: customDomains, workspaces: 1, workspace_members: 2 } },
  usage: { custom_domains: { used, suspended: 0 }, workspaces: { used: 0, suspended: 0 } },
});

const domain = (id: string, name: string, extra: object = {}) =>
  ({ id, name, owner_id: 'u', verification_status: 'Verified' as const, verification_reason: '', ...extra });

describe('plan', () => {
  beforeEach(() => {
    vi.resetAllMocks();
    api.list.mockResolvedValue({
      data: [domain('d1', 'go.example.com'), domain('d2', 'new.example.com', { suspended_by_plan: true })],
      pagination: { page: 1, page_size: 100, total_count: 2, total_pages: 1 },
    });
  });

  const show = async () => {
    render(<MemoryRouter><Domains /></MemoryRouter>);
    await screen.findByText('new.example.com');
  };

  it('locks adding a domain at the limit, with an upgrade hint', async () => {
    mockPlan = plan(1, 1);
    await show();
    expect(screen.getAllByRole('button', { name: /Add Domain/ })[0]).toBeDisabled();
    expect(screen.getByRole('note')).toHaveTextContent('Your plan allows 1 custom domain, and 1 are in use.');
  });

  it('allows adding below the limit or when unlimited', async () => {
    mockPlan = plan(null, 5);
    await show();
    expect(screen.getAllByRole('button', { name: /Add Domain/ })[0]).toBeEnabled();
    expect(screen.queryByRole('note')).toBeNull();
  });

  it('marks suspended domains and swaps one in place of an active one', async () => {
    mockPlan = plan(1, 1);
    (apiService.plans.swapDomain as Mock).mockResolvedValue(undefined);
    await show();
    expect(screen.getByText('Suspended by plan')).toBeInTheDocument();
    fireEvent.change(screen.getByLabelText('Make new.example.com active in place of'), { target: { value: 'd1' } });
    await waitFor(() => expect(apiService.plans.swapDomain).toHaveBeenCalledWith('d2', 'd1'));
    await waitFor(() => expect(mockRefreshEntitlements).toHaveBeenCalled());
  });
});

describe('the certificate of a domain', () => {
  const listed = (certificate?: object) =>
    api.list.mockResolvedValue({
      data: [{ id: 'd1', name: 'go.example.com', owner_id: 'u', verification_status: 'Verified', verification_reason: '', certificate }],
      pagination: { page: 1, page_size: 100, total_count: 1, total_pages: 1 },
    } as any);

  beforeEach(() => {
    vi.resetAllMocks();
    mockPlan = null;
  });
  afterEach(() => vi.useRealTimers());

  it.each([
    ['issuing', 'Issuing certificate', /without a browser warning once the certificate is ready/],
    ['failed', 'No certificate', /couldn't get .* must allow letsencrypt\.org/],
    ['expired', 'Certificate expired', /couldn't renew .* must allow letsencrypt\.org/],
  ])('is explained when it is %s', async (state, label, note) => {
    listed({ state });
    render(<Domains />);
    expect(await screen.findByText(label)).toBeInTheDocument();
    expect(screen.getByText(note)).toBeInTheDocument();
    expect(screen.getByText('Verified')).toBeInTheDocument();
  });

  it.each([[{ state: 'valid', expires_at: '2099-01-01T00:00:00Z' }], [undefined]])('is not mentioned for %j', async (certificate) => {
    listed(certificate);
    render(<Domains />);
    await screen.findByText('Verified');
    expect(screen.queryByText(/certificate/i)).toBeNull();
  });

  it('refreshes while being issued and leaves the rest of the page alone', async () => {
    vi.useFakeTimers();
    vi.spyOn(console, 'error').mockImplementation(() => {});
    api.getDnsConfig.mockResolvedValue({ txt_record_name: '_c', allowed_ipv4: ['203.0.113.10'], allowed_ipv6: [] });
    listed({ state: 'issuing' });
    render(<Domains />);
    await act(() => vi.advanceTimersByTimeAsync(0));
    fireEvent.click(screen.getByRole('button', { name: 'DNS Configuration Instructions' }));
    fireEvent.change(screen.getByRole('textbox', { name: 'Search domains' }), { target: { value: 'go.' } });
    fireEvent.click(screen.getByRole('button', { name: 'Add Domain' }));
    fireEvent.change(screen.getByLabelText('Domain name'), { target: { value: 'new.example.com' } });

    api.list.mockRejectedValueOnce(new Error('offline'));
    await act(() => vi.advanceTimersByTimeAsync(10_000));
    expect(screen.getByText('Issuing certificate')).toBeInTheDocument();

    listed({ state: 'valid' });
    await act(() => vi.advanceTimersByTimeAsync(10_000));
    expect(screen.queryByText('Issuing certificate')).toBeNull();
    expect(screen.getByLabelText('Domain name')).toHaveValue('new.example.com');
    expect(screen.getByLabelText('Search domains')).toHaveValue('go.');
    expect(screen.getByTestId('dns-txt')).toBeInTheDocument();

    expect(api.list).toHaveBeenCalledTimes(3);
    await act(() => vi.advanceTimersByTimeAsync(60_000));
    expect(api.list).toHaveBeenCalledTimes(3);
  });
});
