import { render, screen, fireEvent, within } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import Clickstream from './ClickstreamUnified';

const mockClick = (id: string, os: string, osVersion: string, browser: string, device: string, isBot = false) => ({
  id,
  owner_id: 'o',
  creator_id: 'o',
  route_id: 'r',
  route_name: `route-${id}`,
  route_domain_name: 'sho.rt',
  workspace_id: 'ws1',
  created: new Date().toISOString(),
  dest: 'https://example.com',
  ip: '127.0.0.1',
  continent: 'EU',
  country: 'DE',
  location: 'Berlin',
  os_family: os,
  os_version: osVersion,
  user_agent_family: browser,
  user_agent_version: '1',
  device_brand: null,
  device_family: device,
  device_model: device,
  session_first: '1970-01-01T00:00:00Z',
  session_clicks: 1,
  is_unique: true,
  is_bot: isBot,
});

const mockEvents = [
  mockClick('iphone', 'iOS', '17.1', 'Mobile Safari', 'iPhone'),
  mockClick('windows', 'Windows', '11', 'Edge', 'Other'),
  mockClick('pixel', 'Android', '14', 'Chrome Mobile', 'Pixel 8'),
  mockClick('insta', 'iOS', '17.1', 'Instagram', 'iPhone'),
  mockClick('google', 'Linux', '', 'Googlebot', 'Spider', true),
  { ...mockClick('gone', 'Windows', '11', 'Edge', 'Other'), route_name: null, route_domain_name: null, dest: 'https://gone.example', country: 'GB', location: 'Unknown' },
];

const getAll = vi.fn();
const getStats = vi.fn();
vi.mock('../services/api', () => ({
  apiService: {
    clickstream: {
      getAll: (workspaceId: string, params: unknown) => { getAll(workspaceId, params); return Promise.resolve(mockEvents); },
      getStats: (workspaceId: string, params: unknown) => { getStats(workspaceId, params); return Promise.resolve({ total_clicks: 5, unique_clicks: 5, bot_clicks: 1 }); },
    },
  },
}));

vi.mock('../contexts/WorkspaceContext', () => ({
  useWorkspace: () => ({ workspaces: [], currentWorkspaceId: 'ws1', entitlements: null, plan: null }),
}));

// An address is split into parts that wrap, so it is found by its whole text.
const findRow = (route: string) =>
  Array.from(document.querySelectorAll('.cs-address')).find((el) => el.textContent === `sho.rt/${route}`)?.closest('tr') ?? null;
const rowOf = (route: string) => {
  const row = findRow(route);
  if (!row) throw new Error(`No row for sho.rt/${route}`);
  return row;
};
const iconNames = (el: HTMLElement) => Array.from(el.querySelectorAll('svg')).map((s) => s.getAttribute('data-icon'));

const renderPage = async () => {
  render(<MemoryRouter><Clickstream /></MemoryRouter>);
  await screen.findByText('route-iphone', { selector: '.cs-path' });
};

// The API refuses a time where it expects a day.
it('asks for clicks by time and for totals by day', async () => {
  await renderPage();
  const time = expect.stringMatching(/^\d{4}-\d\d-\d\dT.*Z$/);
  const day = expect.stringMatching(/^\d{4}-\d\d-\d\d$/);
  expect(getAll).toHaveBeenCalledWith('ws1', { from: time, to: time });
  expect(getStats).toHaveBeenCalledWith('ws1', { from: day, to: day });
});

describe('Clickstream device column', () => {
  it('shows the device type with the model under it', async () => {
    await renderPage();
    const cell = within(rowOf('route-iphone')).getByTestId('cs-device-cell');
    expect(cell).toHaveTextContent('Mobile');
    expect(cell).toHaveTextContent('iPhone');
    expect(iconNames(cell)).toEqual(['mobile']);
  });

  it('leaves out a model that carries no information', async () => {
    await renderPage();
    const cell = within(rowOf('route-windows')).getByTestId('cs-device-cell');
    expect(cell).toHaveTextContent(/^Desktop$/);
    expect(iconNames(cell)).toEqual(['desktop']);
  });
});

describe('Clickstream browser and OS column', () => {
  it('puts icons before the browser and the system', async () => {
    await renderPage();
    const cell = within(rowOf('route-pixel')).getByTestId('cs-ua-cell');
    expect(cell).toHaveTextContent('Chrome Mobile');
    expect(cell).toHaveTextContent('Android 14');
    expect(iconNames(cell)).toEqual(['chrome', 'android']);
  });

  it('uses the generic icon for an unrecognised browser', async () => {
    await renderPage();
    const cell = within(rowOf('route-insta')).getByTestId('cs-ua-cell');
    expect(cell).toHaveTextContent('Instagram');
    expect(iconNames(cell)).toEqual(['generic-browser', 'apple']);
  });
});

describe('Clickstream device filter', () => {
  const choose = (label: string) => {
    fireEvent.click(screen.getByRole('button', { name: /all devices/i }));
    const menu = document.querySelector('.app-select-menu') as HTMLElement;
    fireEvent.click(within(menu).getByText(label));
  };

  it('lists only mobile clicks for Mobile', async () => {
    await renderPage();
    choose('Mobile');
    expect(findRow('route-iphone')).not.toBeNull();
    expect(findRow('route-pixel')).not.toBeNull();
    expect(findRow('route-insta')).not.toBeNull();
    expect(findRow('route-windows')).toBeNull();
    expect(findRow('route-google')).toBeNull();
  });

  it('lists only bot clicks for Bot', async () => {
    await renderPage();
    choose('Bot');
    expect(findRow('route-google')).not.toBeNull();
    expect(findRow('route-iphone')).toBeNull();
    expect(findRow('route-windows')).toBeNull();
  });
});

describe('Clickstream rows', () => {
  it('name bot events as such, and only those', async () => {
    await renderPage();
    expect(within(rowOf('route-google')).getByText('Bot', { selector: '.status-label' })).toBeInTheDocument();
    expect(within(rowOf('route-iphone')).queryByText('Bot', { selector: '.status-label' })).toBeNull();
  });

  it('show every recorded field', async () => {
    await renderPage();
    const row = rowOf('route-pixel');
    for (const text of ['sho.rt/', 'route-pixel', /example\.com/, 'Germany, Berlin', '127.0.0.1', 'Pixel 8', 'Chrome Mobile', 'Android 14', 'New']) {
      expect(within(row).getByText(text)).toBeInTheDocument();
    }
  });

  it('stop refreshing when paused', async () => {
    await renderPage();
    fireEvent.click(screen.getByRole('button', { name: 'Pause' }));
    expect(screen.getByText('Paused')).toBeInTheDocument();
    expect(screen.getByText('Updates paused')).toBeInTheDocument();
  });
});

describe('Clickstream route address', () => {
  const search = (value: string) =>
    fireEvent.change(screen.getByRole('textbox', { name: /search routes/i }), { target: { value } });

  it('joins the domain and the path', async () => {
    await renderPage();
    expect(rowOf('route-iphone').querySelector('.cs-address')).toHaveTextContent(/^sho\.rt\/route-iphone$/);
  });

  it('says when the route is unknown and keeps its destination', async () => {
    await renderPage();
    const row = screen.getByText('Unknown route').closest('tr') as HTMLElement;
    expect(within(row).getByText(/gone\.example/)).toBeInTheDocument();
  });

  it.each(['sho.rt/route-ip', 'route-iphone', 'SHO.RT/Route-iPhone'])('is found by "%s"', async (value) => {
    await renderPage();
    search(value);
    expect(findRow('route-iphone')).not.toBeNull();
    expect(findRow('route-windows')).toBeNull();
    expect(screen.queryByText('Unknown route')).toBeNull();
  });

  it('is found by its domain', async () => {
    await renderPage();
    search('sho.rt');
    expect(findRow('route-iphone')).not.toBeNull();
    expect(findRow('route-windows')).not.toBeNull();
    expect(screen.queryByText('Unknown route')).toBeNull();
  });

  it('is found by its destination', async () => {
    await renderPage();
    search('gone.example');
    expect(screen.getByText('Unknown route')).toBeInTheDocument();
    expect(findRow('route-iphone')).toBeNull();
  });
});

describe('Clickstream place', () => {
  it('is the country alone when the city is not known', async () => {
    await renderPage();
    const row = screen.getByText('Unknown route').closest('tr') as HTMLElement;
    expect(within(row).getByText('United Kingdom')).toBeInTheDocument();
  });

  it.each(['germany', 'DE', 'Germany, Ber', 'berlin'])('is found by "%s"', async (value) => {
    await renderPage();
    fireEvent.change(screen.getByRole('textbox', { name: /search routes/i }), { target: { value } });
    expect(findRow('route-iphone')).not.toBeNull();
    expect(screen.queryByText('Unknown route')).toBeNull();
  });
});
