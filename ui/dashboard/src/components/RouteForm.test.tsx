import type { Mock } from 'vitest';
import { render, screen, fireEvent, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import RouteForm from './RouteForm';
import { RouteDto } from '../services/api';

vi.mock('../services/api', () => ({ apiService: {} }));
vi.mock('../contexts/WorkspaceContext', () => ({ useWorkspace: () => ({ currentWorkspaceId: 'w1' }) }));

const route = (properties: object): RouteDto =>
  ({
    id: 'r1', switch: 'main', link: 'promo', dest: 'https://example.com', destFormat: 'Http', code: 302, ttl: 0,
    status: 'Active', terminal: 'External', policy: 'Basic', domainId: 'd1',
    properties: { routeId: 'r1', domainId: 'd1', ownerId: 'u', scripts: [], tags: [], custom: {}, opengraph: false, allowDebug: false, ...properties },
  }) as RouteDto;

const domains: any[] = [{ id: 'd1', name: 'go.example.com', verificationStatus: 'Verified' }];
const label = 'Exclude from conversion tracking';

function open(properties: object) {
  const onSave = vi.fn().mockResolvedValue(undefined);
  render(<RouteForm route={route(properties)} domains={domains} onSave={onSave} onCancel={vi.fn()} />);
  return onSave;
}

async function save(onSave: Mock) {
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

  it('cannot turn on the opt-out switch without a workspace', async () => {
    open({});
    const toggle = screen.getByRole('switch', { name: label });
    expect(toggle).toBeDisabled();
    await userEvent.click(toggle);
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
    expect(title()).toBeInvalid();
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

describe('creating a route', () => {
  const two: any[] = [
    { id: 'd1', name: 'go.example.com', verificationStatus: 'Verified' },
    { id: 'd2', name: 'links.example.com', verificationStatus: 'Verified' },
  ];
  const address = () => screen.getByTestId('short-address');

  it('shows the short address as the domain and link change', () => {
    render(<RouteForm domains={two} onSave={vi.fn()} onCancel={vi.fn()} />);
    expect(screen.getByRole('heading', { name: 'Create New Route' })).toBeInTheDocument();
    expect(address()).toHaveTextContent('Select a domain first');
    fireEvent.click(screen.getByRole('button', { name: /^Domain:/ }));
    fireEvent.click(screen.getByRole('button', { name: 'links.example.com' }));
    fireEvent.change(screen.getByLabelText(/Short Link/), { target: { value: 'spring-sale' } });
    expect(address()).toHaveTextContent('links.example.com/spring-sale');
  });

  it('moves to the first field that needs a correction', () => {
    render(<RouteForm domains={domains} onSave={vi.fn()} onCancel={vi.fn()} />);
    fireEvent.click(screen.getByRole('button', { name: 'Create Route' }));
    expect(screen.getByLabelText(/Short Link/)).toHaveFocus();
    expect(screen.getByLabelText(/Short Link/)).toHaveAccessibleDescription('Short link is required');
  });
});

describe('editing a route', () => {
  it('shows what is fixed as text', () => {
    render(
      <RouteForm
        route={route({ workspaceId: 'w1' })}
        domains={domains}
        workspaces={[{ id: 'w1', name: 'Northwind' }]}
        showWorkspace
        onSave={vi.fn()}
        onCancel={vi.fn()}
      />
    );
    for (const value of ['Northwind', 'go.example.com', 'promo']) {
      expect(screen.getByText(value).tagName).toBe('DD');
    }
    expect(screen.getAllByText(/cannot be changed/)).toHaveLength(1);
    expect(screen.getByLabelText(/Destination URL/)).toBeEnabled();
    expect(screen.queryByLabelText(/Short Link/)).toBeNull();
  });
});

describe('form sections', () => {
  const section = (title: string) => screen.getByText(title).closest('details') as HTMLDetailsElement;
  // jsdom opens and closes <details> without telling React.
  const setOpen = (title: string, open: boolean) => {
    section(title).open = open;
    fireEvent(section(title), new Event('toggle'));
  };
  const heading = (title: string) => section(title).querySelector('summary');

  it('show their value in the heading', () => {
    const conditions = [
      { dest: 'https://a.example', condition: { country: { eq: 'DE' } } },
      { dest: 'https://b.example', condition: { os: { eq: 'iOS' } } },
    ];
    render(
      <RouteForm
        route={{ ...route({ workspaceId: 'w1', tags: ['sale'], allowDebug: true }), code: 301, conditions } as RouteDto}
        domains={domains}
        onSave={vi.fn()}
        onCancel={vi.fn()}
      />
    );
    setOpen('Conditional Routes', false);
    expect(section('Conditional Routes')).not.toHaveAttribute('open');
    expect(heading('Conditional Routes')).toHaveTextContent('2 conditions');
    expect(heading('Redirect Options')).toHaveTextContent('301');
    expect(heading('Tags & Options')).toHaveTextContent('sale · Debug');
  });

  it('say that nothing is set', () => {
    open({ workspaceId: 'w1' });
    expect(heading('Redirect Options')).toHaveTextContent('302');
    expect(heading('Conditional Routes')).toHaveTextContent('None');
    expect(heading('Tags & Options')).toHaveTextContent('Default');
  });

  it('open for an error inside them', () => {
    const onSave = open({ workspaceId: 'w1', opengraph: true });
    setOpen('Tags & Options', false);
    fireEvent.click(screen.getByRole('button', { name: 'Update Route' }));
    expect(section('Tags & Options')).toHaveAttribute('open');
    expect(screen.getByLabelText(/Preview title/)).toHaveFocus();
    expect(section('Conditional Routes')).not.toHaveAttribute('open');
    expect(onSave).not.toHaveBeenCalled();
  });

  it('open for a condition without a destination', () => {
    const onSave = open({ workspaceId: 'w1' });
    fireEvent.click(screen.getByRole('button', { name: 'Add condition' }));
    setOpen('Conditional Routes', false);
    fireEvent.click(screen.getByRole('button', { name: 'Update Route' }));
    expect(section('Conditional Routes')).toHaveAttribute('open');
    expect(screen.getByLabelText('Destination URL of condition 1')).toHaveFocus();
    expect(onSave).not.toHaveBeenCalled();
  });
});

const addRule = (condition: number, rule: string) => {
  const block = within(screen.getByRole('group', { name: `Condition ${condition}` }));
  fireEvent.click(block.getByRole('button', { name: /^Rule: / }));
  fireEvent.click(screen.getByRole('button', { name: rule }));
};

describe('rules of a condition', () => {
  const addCondition = () => {
    fireEvent.click(screen.getByRole('button', { name: 'Add condition' }));
    fireEvent.change(screen.getByLabelText('Destination URL of condition 1'), { target: { value: 'https://a.example' } });
  };

  it('are required', () => {
    const onSave = open({ workspaceId: 'w1' });
    addCondition();
    fireEvent.click(screen.getByRole('button', { name: 'Update Route' }));
    expect(screen.getByText('Add at least one rule')).toBeInTheDocument();
    expect(onSave).not.toHaveBeenCalled();
  });

  it('start a random split at half', async () => {
    const onSave = open({ workspaceId: 'w1' });
    addCondition();
    addRule(1, 'Random (A/B)');
    fireEvent.click(screen.getByRole('button', { name: 'Update Route' }));
    await waitFor(() => expect(onSave).toHaveBeenCalled());
    expect(onSave.mock.calls[0][0].conditions[0].condition).toEqual({ rnd: { lt: 50 } });
  });

  it('keep showing a saved value that is no longer offered', () => {
    const conditions = [{ dest: 'https://a.example', condition: { country: { eq: 'UK' } } }];
    render(<RouteForm route={{ ...route({ workspaceId: 'w1' }), conditions } as any} domains={domains} onSave={vi.fn()} onCancel={vi.fn()} />);
    fireEvent.click(screen.getByRole('button', { name: 'Expand' }));
    expect(screen.getByRole('button', { name: 'Country: UK' })).toBeInTheDocument();
  });
});

describe('order of conditions', () => {
  it('can be changed with buttons', async () => {
    const onSave = open({ workspaceId: 'w1' });
    ['https://a.example', 'https://b.example'].forEach((dest, i) => {
      fireEvent.click(screen.getByRole('button', { name: 'Add condition' }));
      fireEvent.change(screen.getByLabelText(`Destination URL of condition ${i + 1}`), { target: { value: dest } });
      addRule(i + 1, 'Random (A/B)');
    });
    expect(screen.getByRole('button', { name: 'Move condition 1 up' })).toBeDisabled();
    expect(screen.getByRole('button', { name: 'Move condition 2 down' })).toBeDisabled();
    fireEvent.click(screen.getByRole('button', { name: 'Move condition 2 up' }));
    fireEvent.click(screen.getByRole('button', { name: 'Update Route' }));
    await waitFor(() => expect(onSave).toHaveBeenCalled());
    expect(onSave.mock.calls[0][0].conditions.map((c: any) => c.dest)).toEqual(['https://b.example', 'https://a.example']);
  });
});

describe('Escape', () => {
  it('leaves the form, but not while a menu is open over it', () => {
    const onCancel = vi.fn();
    render(
      <>
        <button aria-haspopup="menu" aria-expanded="true">Account</button>
        <RouteForm route={route({ workspaceId: 'w1' })} domains={domains} onSave={vi.fn()} onCancel={onCancel} />
      </>
    );
    fireEvent.keyDown(document, { key: 'Escape' });
    expect(onCancel).not.toHaveBeenCalled();
    screen.getByRole('button', { name: 'Account' }).setAttribute('aria-expanded', 'false');
    fireEvent.keyDown(document, { key: 'Escape' });
    expect(onCancel).toHaveBeenCalled();
  });
});

describe('two conditions', () => {
  const at = (n: number) => within(screen.getByRole('group', { name: `Condition ${n}` }));

  it('can be added to a route and saved', async () => {
    const onSave = open({ workspaceId: 'w1' });
    ['https://example.com/a', 'https://example.com/b'].forEach((dest, i) => {
      fireEvent.click(screen.getByRole('button', { name: 'Add condition' }));
      fireEvent.change(at(i + 1).getByLabelText(`Destination URL of condition ${i + 1}`), { target: { value: dest } });
      addRule(i + 1, 'Random (A/B)');
    });
    fireEvent.click(screen.getByRole('button', { name: 'Update Route' }));
    await waitFor(() => expect(onSave).toHaveBeenCalled());
    expect(onSave.mock.calls[0][0].conditions.map((c: any) => c.dest)).toEqual(['https://example.com/a', 'https://example.com/b']);
  });

  it('of an existing route can be edited and reordered', async () => {
    const onSave = vi.fn().mockResolvedValue(undefined);
    const conditions = [
      { condition: { country: { eq: 'DE' } }, dest: 'https://example.com/de' },
      { condition: { os: { eq: 'iOS' } }, dest: 'https://example.com/ios' },
    ];
    render(<RouteForm route={{ ...route({ workspaceId: 'w1' }), conditions } as any} domains={domains} onSave={onSave} onCancel={vi.fn()} />);
    fireEvent.change(at(2).getByLabelText('Destination URL of condition 2'), { target: { value: 'https://example.com/iphone' } });
    fireEvent.click(screen.getByRole('button', { name: 'Move condition 2 up' }));
    fireEvent.click(screen.getByRole('button', { name: 'Update Route' }));
    await waitFor(() => expect(onSave).toHaveBeenCalled());
    expect(onSave.mock.calls[0][0].conditions).toEqual([
      { condition: { os: { eq: 'iOS' } }, dest: 'https://example.com/iphone' },
      conditions[0],
    ]);
  });
});
