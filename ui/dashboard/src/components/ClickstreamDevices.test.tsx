import { render, screen, fireEvent, within } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import Clickstream from './ClickstreamUnified';

const mockClick = (id: string, os: string, osVersion: string, browser: string, device: string, isBot = false) => ({
  id,
  ownerId: 'o',
  creatorId: 'o',
  routeId: 'r',
  routeName: `route-${id}`,
  routeDomainName: 'sho.rt',
  workspaceId: 'ws1',
  created: new Date().toISOString(),
  dest: 'https://example.com',
  ip: '127.0.0.1',
  continent: 'EU',
  country: 'DE',
  location: 'Berlin',
  osFamily: os,
  osVersion,
  userAgentFamily: browser,
  userAgentVersion: '1',
  deviceBrand: null,
  deviceFamily: device,
  deviceModel: device,
  sessionFirst: '1970-01-01T00:00:00Z',
  sessionClicks: 1,
  isUnique: true,
  isBot,
});

const mockEvents = [
  mockClick('iphone', 'iOS', '17.1', 'Mobile Safari', 'iPhone'),
  mockClick('windows', 'Windows', '11', 'Edge', 'Other'),
  mockClick('pixel', 'Android', '14', 'Chrome Mobile', 'Pixel 8'),
  mockClick('insta', 'iOS', '17.1', 'Instagram', 'iPhone'),
  mockClick('google', 'Linux', '', 'Googlebot', 'Spider', true),
];

jest.mock('../services/api', () => ({
  apiService: {
    clickstream: {
      getAll: () => Promise.resolve(mockEvents),
      getStats: () => Promise.resolve({ totalClicks: 5, uniqueClicks: 5, botClicks: 1 }),
    },
  },
}));

jest.mock('../contexts/WorkspaceContext', () => ({
  useWorkspace: () => ({ workspaces: [], currentWorkspaceId: 'ws1', entitlements: null, plan: null }),
}));

const rowOf = (routeName: string) => screen.getByText(routeName).closest('tr') as HTMLElement;
const iconNames = (el: HTMLElement) => Array.from(el.querySelectorAll('svg')).map((s) => s.getAttribute('data-icon'));

const renderPage = async () => {
  render(<MemoryRouter><Clickstream /></MemoryRouter>);
  await screen.findByText('route-iphone');
};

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
    expect(screen.getByText('route-iphone')).toBeInTheDocument();
    expect(screen.getByText('route-pixel')).toBeInTheDocument();
    expect(screen.getByText('route-insta')).toBeInTheDocument();
    expect(screen.queryByText('route-windows')).toBeNull();
    expect(screen.queryByText('route-google')).toBeNull();
  });

  it('lists only bot clicks for Bot', async () => {
    await renderPage();
    choose('Bot');
    expect(screen.getByText('route-google')).toBeInTheDocument();
    expect(screen.queryByText('route-iphone')).toBeNull();
    expect(screen.queryByText('route-windows')).toBeNull();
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
    for (const text of ['sho.rt', /example\.com/, 'Berlin, DE', '127.0.0.1', 'Pixel 8', 'Chrome Mobile', 'Android 14', 'New']) {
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
