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
    // OpenGraph needs a preview title before it can be saved.
    if (key === 'opengraph') {
      fireEvent.change(screen.getByLabelText(/Preview title/), { target: { value: 'Spring sale' } });
    }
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

describe('link preview', () => {
  const openGraph = () => screen.getByRole('switch', { name: 'Enable OpenGraph' });
  const title = () => screen.getByLabelText(/Preview title/);
  const description = () => screen.getByLabelText('Preview description');
  const image = () => screen.getByLabelText('Preview image URL');
  const update = () => fireEvent.click(screen.getByRole('button', { name: 'Update Route' }));

  it('shows its fields only while OpenGraph is on', () => {
    open({ workspaceId: 'w1' });
    expect(screen.queryByLabelText(/Preview title/)).not.toBeInTheDocument();
    fireEvent.click(openGraph());
    expect(title()).toBeInTheDocument();
    expect(description()).toBeInTheDocument();
    expect(image()).toBeInTheDocument();
    expect(screen.getByText(/Apps keep a preview for a while/)).toBeInTheDocument();
    fireEvent.click(openGraph());
    expect(screen.queryByLabelText(/Preview title/)).not.toBeInTheDocument();
  });

  it('keeps its values while OpenGraph is off', async () => {
    const onSave = open({ workspaceId: 'w1', opengraph: true, ogTitle: 'Spring sale', ogImageUrl: 'https://cdn.example.com/a.png' });
    expect(title()).toHaveValue('Spring sale');
    fireEvent.click(openGraph());
    fireEvent.click(openGraph());
    expect(title()).toHaveValue('Spring sale');
    expect(image()).toHaveValue('https://cdn.example.com/a.png');

    // Saved while off, they are still sent, so the API keeps them.
    fireEvent.click(openGraph());
    update();
    await waitFor(() => expect(onSave).toHaveBeenCalled());
    const props = onSave.mock.calls[0][0].properties;
    expect(props.opengraph).toBe(false);
    expect(props.ogTitle).toBe('Spring sale');
  });

  it('is not saved without a title', () => {
    const onSave = open({ workspaceId: 'w1' });
    fireEvent.click(openGraph());
    update();
    expect(screen.getByText(/preview title is required/i)).toBeInTheDocument();
    expect(title()).toHaveClass('rf-input-error');
    expect(onSave).not.toHaveBeenCalled();
  });

  it('is not saved with a title that is too long', () => {
    const onSave = open({ workspaceId: 'w1', opengraph: true });
    fireEvent.change(title(), { target: { value: 't'.repeat(201) } });
    update();
    expect(screen.getByText('Use at most 200 characters')).toBeInTheDocument();
    expect(onSave).not.toHaveBeenCalled();
  });

  it('is not saved with a description that is too long', () => {
    const onSave = open({ workspaceId: 'w1', opengraph: true, ogTitle: 'Sale' });
    fireEvent.change(description(), { target: { value: 'd'.repeat(501) } });
    update();
    expect(screen.getByText('Use at most 500 characters')).toBeInTheDocument();
    expect(onSave).not.toHaveBeenCalled();
  });

  it('is not saved with an image that is not https', () => {
    const onSave = open({ workspaceId: 'w1', opengraph: true, ogTitle: 'Sale' });
    fireEvent.change(image(), { target: { value: 'http://example.com/card.png' } });
    update();
    expect(screen.getByText(/Use a full https address/)).toBeInTheDocument();
    expect(onSave).not.toHaveBeenCalled();
  });

  it('explains a bad image address when leaving the field', () => {
    open({ workspaceId: 'w1', opengraph: true, ogTitle: 'Sale' });
    fireEvent.change(image(), { target: { value: 'card.png' } });
    fireEvent.blur(image());
    expect(screen.getByText(/Use a full https address/)).toBeInTheDocument();
    fireEvent.change(image(), { target: { value: 'https://cdn.example.com/card.png' } });
    expect(screen.queryByText(/Use a full https address/)).not.toBeInTheDocument();
  });

  it('saves all three fields', async () => {
    const onSave = open({ workspaceId: 'w1' });
    fireEvent.click(openGraph());
    fireEvent.change(title(), { target: { value: 'Spring sale' } });
    fireEvent.change(description(), { target: { value: 'Everything 20% off' } });
    fireEvent.change(image(), { target: { value: 'https://cdn.example.com/card.png' } });
    update();
    await waitFor(() => expect(onSave).toHaveBeenCalled());
    expect(onSave.mock.calls[0][0].properties).toMatchObject({
      opengraph: true,
      ogTitle: 'Spring sale',
      ogDescription: 'Everything 20% off',
      ogImageUrl: 'https://cdn.example.com/card.png',
    });
  });

  it('can clear the description', async () => {
    const onSave = open({ workspaceId: 'w1', opengraph: true, ogTitle: 'Sale', ogDescription: 'Old' });
    fireEvent.change(description(), { target: { value: '' } });
    update();
    await waitFor(() => expect(onSave).toHaveBeenCalled());
    // An empty value clears it in the API; leaving it out would keep 'Old'.
    expect(onSave.mock.calls[0][0].properties.ogDescription).toBe('');
  });
});
