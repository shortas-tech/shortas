import { render, screen, fireEvent, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import RouteForm from './RouteForm';
import { RouteDto } from '../services/api';

jest.mock('../services/api', () => ({ apiService: {} }));
jest.mock('../contexts/WorkspaceContext', () => ({ useWorkspace: () => ({ currentWorkspaceId: 'w1' }) }));

const route = (properties: object): RouteDto =>
  ({
    id: 'r1', switch: 'main', link: 'promo', dest: 'https://example.com', destFormat: 'Http', code: 302, ttl: 0,
    status: 'Active', terminal: 'External', policy: 'Basic', domainId: 'd1',
    properties: { routeId: 'r1', domainId: 'd1', ownerId: 'u', scripts: [], tags: [], custom: {}, opengraph: false, allowDebug: false, ...properties },
  }) as RouteDto;

const domains: any[] = [{ id: 'd1', name: 'go.example.com', verificationStatus: 'Verified' }];
const label = 'Exclude from conversion tracking';

function open(properties: object) {
  const onSave = jest.fn().mockResolvedValue(undefined);
  render(<RouteForm route={route(properties)} domains={domains} onSave={onSave} onCancel={jest.fn()} />);
  return onSave;
}

async function save(onSave: jest.Mock) {
  fireEvent.click(screen.getByRole('button', { name: 'Update Route' }));
  await waitFor(() => expect(onSave).toHaveBeenCalled());
  return onSave.mock.calls[0][0].properties.conversionOptOut;
}

describe('conversion opt-out', () => {
  it('is saved when set', async () => {
    const onSave = open({ workspaceId: 'w1' });
    expect(screen.getByLabelText(label)).not.toBeChecked();
    fireEvent.click(screen.getByLabelText(label));
    expect(await save(onSave)).toBe(true);
  });

  it('is displayed and can be cleared', async () => {
    const onSave = open({ workspaceId: 'w1', conversionOptOut: true });
    expect(screen.getByLabelText(label)).toBeChecked();
    fireEvent.click(screen.getByLabelText(label));
    expect(await save(onSave)).toBe(false);
  });

  it('is explained for routes without a workspace', () => {
    open({});
    const explanation = screen.getByText(/belongs to no workspace, so it cannot drive conversions/);
    expect(explanation.closest('details')).toHaveAttribute('open');
    expect(screen.getByLabelText(label)).toBeDisabled();
  });
});

describe('option switches', () => {
  it.each([
    ['Enable OpenGraph', 'opengraph'],
    ['Allow Debug', 'allowDebug'],
    ['Exclude from conversion tracking', 'conversionOptOut'],
  ])('%s is a switch that toggles and saves', async (name, key) => {
    const onSave = open({ workspaceId: 'w1' });
    const toggle = screen.getByRole('switch', { name });
    expect(toggle).not.toBeChecked();
    fireEvent.click(toggle);
    expect(toggle).toBeChecked();
    fireEvent.click(screen.getByRole('button', { name: 'Update Route' }));
    await waitFor(() => expect(onSave).toHaveBeenCalled());
    expect(onSave.mock.calls[0][0].properties[key]).toBe(true);
  });

  it('toggles from its label text', () => {
    open({ workspaceId: 'w1' });
    fireEvent.click(screen.getByText('Allow Debug'));
    expect(screen.getByRole('switch', { name: 'Allow Debug' })).toBeChecked();
  });

  it('describes the opt-out switch with its helper text', () => {
    open({ workspaceId: 'w1' });
    expect(screen.getByRole('switch', { name: label })).toHaveAccessibleDescription(/shortas_cid is added/);
  });

  it('cannot turn on the opt-out switch without a workspace', () => {
    open({});
    const toggle = screen.getByRole('switch', { name: label });
    expect(toggle).toBeDisabled();
    userEvent.click(toggle);
    expect(toggle).not.toBeChecked();
  });
});

describe('destination', () => {
  it('without a scheme is explained and not saved', () => {
    const onSave = open({ workspaceId: 'w1' });
    fireEvent.change(screen.getByPlaceholderText('https://example.com/destination'), { target: { value: '//example.com/x' } });
    fireEvent.click(screen.getByRole('button', { name: 'Update Route' }));
    expect(screen.getByText(/Use a full address/)).toBeInTheDocument();
    expect(onSave).not.toHaveBeenCalled();
  });
});
