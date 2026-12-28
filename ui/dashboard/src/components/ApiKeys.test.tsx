import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import ApiKeys from './ApiKeys';
import { apiService } from '../services/api';

let mockWorkspaceState: any = {};
const mockConfirm = vi.fn();
const mockToast = vi.fn();

vi.mock('../contexts/WorkspaceContext', () => ({ useWorkspace: () => mockWorkspaceState }));
vi.mock('../contexts/AlertContext', () => ({ useAlert: () => ({ showConfirm: mockConfirm, showToast: mockToast }) }));
vi.mock('../config/auth', () => ({ getUserInfo: () => ({ sub: 'me', roles: [] }) }));
vi.mock('../services/api', () => ({
  apiService: { apiKeys: { list: vi.fn(), create: vi.fn(), rotate: vi.fn(), revoke: vi.fn() } },
}));

const api = vi.mocked(apiService.apiKeys);

const state = (userRole: string, enabled = true, id = 'w1') => ({
  workspaces: [{ id: 'w1', name: 'Team', user_role: userRole }, { id: 'w2', name: 'Other', user_role: userRole }],
  currentWorkspaceId: id,
  plan: null,
  entitlements: { workspace_id: id, suspended: false, entitlements: { plan_key: 'x', values: { api: enabled } }, member_usage: { used: 0, suspended: 0 } },
});

const key = (over: object = {}) => ({
  id: 'k1', workspace_id: 'w1', name: 'Newsletter', prefix: 'shortas_AbC', can_write: true, user_id: 'me',
  creator_email: 'me@example.com', created_at: '2026-12-01T10:00:00Z', expires_at: null, last_used_at: null, previous_works_until: null,
  ...over,
});
const theirs = key({ id: 'k2', name: 'Shop', can_write: false, user_id: 'ann', creator_email: 'ann@example.com' });
const SECRET = 'shortas_AbC_the-secret';

const show = async () => {
  const view = render(<MemoryRouter><ApiKeys /></MemoryRouter>);
  await waitFor(() => expect(screen.queryByText('Loading API keys...')).not.toBeInTheDocument());
  return view;
};
const row = (name: string) => screen.getByText(name).closest('tr')!;
const open = (name: string) => fireEvent.click(screen.getByRole('button', { name: `Actions for ${name}` }));

describe('ApiKeys', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    window.__APP_ENV__ = { REACT_APP_PROXY_API_URL: 'https://api.example.com/' };
    mockWorkspaceState = state('Owner');
    api.list.mockResolvedValue([key(), theirs] as any);
  });
  afterEach(() => { delete window.__APP_ENV__; });

  it('lists the keys of everyone to the Owner, with who created each', async () => {
    await show();
    expect(api.list).toHaveBeenCalledWith('w1');
    expect(row('Newsletter')).toHaveTextContent('shortas_AbC…');
    expect(row('Newsletter')).toHaveTextContent('Read and write');
    expect(row('Newsletter')).toHaveTextContent('by you');
    expect(row('Shop')).toHaveTextContent('Read-only');
    expect(row('Shop')).toHaveTextContent('by ann@example.com');
    expect(screen.getByLabelText('address of the API')).toHaveTextContent('https://api.example.com');
  });

  it('lets only its creator rotate a key, and the Owner revoke any', async () => {
    await show();
    open('Newsletter');
    expect(screen.getAllByRole('menuitem').map((i) => i.textContent)).toEqual(['Rotate', 'Revoke']);
    fireEvent.keyDown(screen.getAllByRole('menuitem')[0], { key: 'Escape' });
    open('Shop');
    expect(screen.getAllByRole('menuitem').map((i) => i.textContent)).toEqual(['Revoke']);
  });

  it('marks an expired key, and shows an old key that still works', async () => {
    api.list.mockResolvedValue([key({ expires_at: '2020-01-01T00:00:00Z' }), key({ id: 'k3', name: 'Rotated', previous_works_until: '2099-01-01T10:00:00Z' })] as any);
    await show();
    expect(row('Newsletter')).toHaveTextContent('Expired');
    expect(row('Rotated')).toHaveTextContent(/key before the rotation works until/i);
    open('Newsletter');
    expect(screen.queryByRole('menuitem', { name: 'Rotate' })).not.toBeInTheDocument();
  });

  it('invites to create the first key', async () => {
    api.list.mockResolvedValue([]);
    await show();
    expect(screen.getByText('No API keys yet')).toBeInTheDocument();
    expect(screen.getAllByRole('button', { name: 'Create key' })).toHaveLength(1);
  });

  it('is locked when the Owner’s plan lacks the API, but keys can be revoked', async () => {
    mockWorkspaceState = state('Owner', false);
    await show();
    expect(screen.getByRole('note')).toHaveTextContent(/part of the Pro and Agency plans/i);
    expect(screen.getByRole('link', { name: /upgrade your plan/i })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Create key' })).not.toBeInTheDocument();
    open('Newsletter');
    expect(screen.getAllByRole('menuitem').map((i) => i.textContent)).toEqual(['Revoke']);
  });

  it('sends a Member to the Owner instead of to their own plan', async () => {
    mockWorkspaceState = state('Member', false);
    await show();
    expect(screen.getByRole('note')).toHaveTextContent('Only the workspace Owner can upgrade their plan.');
  });

  it('creates a read-only key without expiry unless told otherwise, and shows it once', async () => {
    api.create.mockResolvedValue({ ...key({ id: 'k9', name: 'Import' }), key: SECRET } as any);
    await show();
    fireEvent.click(screen.getByRole('button', { name: 'Create key' }));
    fireEvent.change(screen.getByLabelText('Name'), { target: { value: ' Import ' } });
    fireEvent.submit(screen.getByLabelText('Name').closest('form')!);
    const dialog = await screen.findByRole('dialog', { name: 'Your key: Import' });
    expect(api.create).toHaveBeenCalledWith('w1', { name: 'Import', can_write: false });
    expect(within(dialog).getByLabelText('API key')).toHaveTextContent(SECRET);
    expect(within(dialog).getByRole('button', { name: 'Copy API key' })).toBeInTheDocument();
    expect(within(dialog).getByLabelText('address of the API')).toHaveTextContent('https://api.example.com');
    // Escape must not lose the key.
    fireEvent.keyDown(document, { key: 'Escape' });
    expect(screen.getByText(SECRET)).toBeInTheDocument();
    fireEvent.click(within(dialog).getByRole('button', { name: 'I have copied it' }));
    expect(screen.queryByText(SECRET)).not.toBeInTheDocument();
    expect(api.list).toHaveBeenCalledTimes(2);
  });

  it('sends the permission and the end of the last day', async () => {
    api.create.mockResolvedValue({ ...key(), key: SECRET } as any);
    await show();
    fireEvent.click(screen.getByRole('button', { name: 'Create key' }));
    fireEvent.change(screen.getByLabelText('Name'), { target: { value: 'Import' } });
    fireEvent.click(screen.getByRole('radio', { name: /read and write/i }));
    fireEvent.change(screen.getByLabelText(/last day/i), { target: { value: '2099-05-01' } });
    fireEvent.submit(screen.getByLabelText('Name').closest('form')!);
    await screen.findByText(SECRET);
    expect(api.create).toHaveBeenCalledWith('w1', { name: 'Import', can_write: true, expires_at: new Date('2099-05-01T23:59:59').toISOString() });
  });

  it('offers a Member only read-only keys', async () => {
    mockWorkspaceState = state('Member');
    await show();
    fireEvent.click(screen.getByRole('button', { name: 'Create key' }));
    expect(screen.queryByRole('radio', { name: /read and write/i })).not.toBeInTheDocument();
    expect(screen.getByText(/allows only read-only keys/i)).toBeInTheDocument();
  });

  it('says why a key was refused and keeps the form', async () => {
    api.create.mockRejectedValue({ response: { data: { message: 'You can have 10 keys in a workspace.' } } });
    await show();
    fireEvent.click(screen.getByRole('button', { name: 'Create key' }));
    fireEvent.submit(screen.getByLabelText('Name').closest('form')!);
    expect(screen.getByRole('alert')).toHaveTextContent('Enter a name');
    expect(api.create).not.toHaveBeenCalled();
    fireEvent.change(screen.getByLabelText('Name'), { target: { value: 'Import' } });
    fireEvent.submit(screen.getByLabelText('Name').closest('form')!);
    expect(await screen.findByText('You can have 10 keys in a workspace.')).toBeInTheDocument();
    expect(screen.getByLabelText('Name')).toHaveValue('Import');
  });

  it.each([[/keep it for 24 hours/i, false], [/stop it now/i, true]])('rotates a key: %s', async (choice, stopOldNow) => {
    api.rotate.mockResolvedValue({ ...key(), key: SECRET } as any);
    await show();
    open('Newsletter');
    fireEvent.click(screen.getByRole('menuitem', { name: 'Rotate' }));
    expect(screen.getByRole('radio', { name: /keep it for 24 hours/i })).toBeChecked();
    fireEvent.click(screen.getByRole('radio', { name: choice }));
    fireEvent.click(screen.getByRole('button', { name: 'Rotate key' }));
    expect(await screen.findByText(SECRET)).toBeInTheDocument();
    expect(api.rotate).toHaveBeenCalledWith('w1', 'k1', stopOldNow);
  });

  it('revokes only after a confirmation', async () => {
    mockConfirm.mockResolvedValueOnce(false).mockResolvedValueOnce(true);
    await show();
    open('Shop');
    await act(async () => { fireEvent.click(screen.getByRole('menuitem', { name: 'Revoke' })); });
    expect(api.revoke).not.toHaveBeenCalled();
    open('Shop');
    await act(async () => { fireEvent.click(screen.getByRole('menuitem', { name: 'Revoke' })); });
    expect(api.revoke).toHaveBeenCalledWith('w1', 'k2');
    expect(mockToast).toHaveBeenCalledWith('Shop is revoked', 'success');
  });

  it('shows a failure to load, and drops a late answer of another workspace', async () => {
    api.list.mockRejectedValueOnce(new Error('offline'));
    const view = await show();
    fireEvent.click(screen.getByRole('button', { name: /retry/i }));
    expect(await screen.findByText('Newsletter')).toBeInTheDocument();

    let answerOther: (keys: any) => void = () => {};
    api.list.mockReturnValueOnce(new Promise((resolve) => { answerOther = resolve; }) as any);
    mockWorkspaceState = state('Owner', true, 'w2');
    view.rerender(<MemoryRouter><ApiKeys /></MemoryRouter>);
    expect(screen.queryByText('Newsletter')).not.toBeInTheDocument();
    mockWorkspaceState = state('Owner');
    view.rerender(<MemoryRouter><ApiKeys /></MemoryRouter>);
    await screen.findByText('Newsletter');
    await act(async () => answerOther([key({ name: 'Late' })]));
    expect(screen.queryByText('Late')).not.toBeInTheDocument();
  });
});
