import { render, screen, waitFor, within } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import RouteConversions from './RouteConversions';
import { apiService, ConversionFigures, ConversionSummaryItem } from '../../services/api';
import { periodDates } from './analyticsFormat';

jest.mock('../../services/api', () => ({
  apiService: { conversions: { routeSummary: jest.fn() } },
}));

const routeSummary = apiService.conversions.routeSummary as jest.Mock;

const figures = (change: Partial<ConversionFigures> = {}): ConversionFigures => ({
  conversions: 0,
  clicks: 400,
  convertingClicks: 0,
  rate: 0,
  currencies: [],
  unattributed: 0,
  ...change,
});

const item = (id: string, name: string, current: Partial<ConversionFigures>, previous: Partial<ConversionFigures> = {}): ConversionSummaryItem => ({
  conversion: { id, name, status: 'Active', currency: 'EUR' },
  summary: { current: figures(current), previous: figures(previous), incompleteFrom: '2026-11-25' },
});

const show = (props: Partial<React.ComponentProps<typeof RouteConversions>> = {}) =>
  render(
    <MemoryRouter>
      <RouteConversions workspaceId="w1" routeId="r1" range="7d" canManage {...props} />
    </MemoryRouter>
  );

beforeEach(() => routeSummary.mockReset());

test('asks for the route period in whole days', async () => {
  routeSummary.mockResolvedValue([]);
  show({ range: '30d' });
  await screen.findByText('Not tracked');
  expect(routeSummary).toHaveBeenCalledWith('w1', 'r1', periodDates(30));
});

test('an untracked route offers to create a conversion, or to view them for Members', async () => {
  routeSummary.mockResolvedValue([]);
  const { unmount } = show();
  expect(await screen.findByRole('link', { name: 'Create a conversion' })).toHaveAttribute('href', '/conversions/new');
  unmount();
  show({ canManage: false });
  expect(await screen.findByRole('link', { name: 'View conversions' })).toHaveAttribute('href', '/conversions');
});

test('a covered route without conversions links to the setup', async () => {
  routeSummary.mockResolvedValue([item('c1', 'Purchase', { conversions: 0 })]);
  show();
  expect(await screen.findByText('No conversions in this period')).toBeInTheDocument();
  expect(screen.getByText(/Tracked by Purchase/)).toBeInTheDocument();
  expect(screen.getByRole('link', { name: 'Check setup' })).toHaveAttribute('href', '/conversions/c1/install');
});

test('shows each conversion with its change, rate and net revenue', async () => {
  routeSummary.mockResolvedValue([
    item(
      'c1',
      'Purchase',
      {
        conversions: 12,
        convertingClicks: 12,
        rate: 0.03,
        currencies: [
          { currency: 'EUR', conversions: 10, netRevenue: '240', averageValue: '24', revenuePerClick: '0.6' },
          { currency: 'USD', conversions: 2, netRevenue: '0', averageValue: null, revenuePerClick: null },
        ],
      },
      { conversions: 8 }
    ),
    item('c2', 'Signup', { conversions: 0 }),
  ]);
  show();
  const link = await screen.findByRole('link', { name: 'Purchase' });
  expect(link).toHaveAttribute('href', '/conversions/c1/analytics');
  const row = screen.getAllByRole('listitem').find((li) => within(li).queryByRole('link', { name: 'Purchase' }))!;
  expect(row).toHaveTextContent('12 conversions');
  expect(row).toHaveTextContent('+50% vs prior 7d');
  expect(row).toHaveTextContent('3.0% rate');
  expect(row).toHaveTextContent('€240.00 net');
  // A currency without revenue adds nothing to read.
  expect(row).not.toHaveTextContent('$');
  expect(screen.getByRole('link', { name: 'Signup' })).toBeInTheDocument();
});

test('reports a failure', async () => {
  routeSummary.mockRejectedValue(new Error('x'));
  show();
  expect(await screen.findByText('Conversions are unavailable right now.')).toBeInTheDocument();
});

test('keeps the previous figures, dimmed, while another route loads', async () => {
  routeSummary.mockResolvedValue([item('c1', 'Purchase', { conversions: 0 })]);
  const view = show();
  await screen.findByText('No conversions in this period');
  let resolve: (v: ConversionSummaryItem[]) => void = () => {};
  routeSummary.mockReturnValue(new Promise((r) => { resolve = r; }));
  view.rerender(
    <MemoryRouter>
      <RouteConversions workspaceId="w1" routeId="r2" range="7d" canManage />
    </MemoryRouter>
  );
  expect(screen.queryByText('Loading…')).toBeNull();
  expect(screen.getByText('No conversions in this period')).toBeInTheDocument();
  expect(screen.getByTestId('route-conversions-body')).toHaveClass('content-refreshing');
  resolve([]);
  expect(await screen.findByText('Not tracked')).toBeInTheDocument();
  await waitFor(() => expect(screen.getByTestId('route-conversions-body')).not.toHaveClass('content-refreshing'));
});
