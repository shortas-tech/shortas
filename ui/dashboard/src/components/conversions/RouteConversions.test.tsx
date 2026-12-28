import type { Mock } from 'vitest';
import { render, screen, waitFor, within } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import RouteConversions from './RouteConversions';
import { RouteConversionStat } from './ConversionStats';
import { useRouteConversions } from './useConversions';
import { apiService, ConversionFigures, ConversionSummaryItem } from '../../services/api';
import { periodDates } from './analyticsFormat';

vi.mock('../../services/api', () => ({
  apiService: { conversions: { routeSummary: vi.fn() } },
}));

const routeSummary = apiService.conversions.routeSummary as Mock;

const figures = (change: Partial<ConversionFigures> = {}): ConversionFigures => ({
  conversions: 0,
  clicks: 400,
  converting_clicks: 0,
  rate: 0,
  currencies: [],
  unattributed: 0,
  ...change,
});

const item = (id: string, name: string, current: Partial<ConversionFigures>, previous: Partial<ConversionFigures> = {}): ConversionSummaryItem => ({
  conversion: { id, name, status: 'Active', currency: 'EUR' },
  summary: { current: figures(current), previous: figures(previous), incomplete_from: '2026-11-25' },
});

/** Route analytics' conversion pieces: the key figure and the card. */
const Route: React.FC<{ routeId?: string; range?: string }> = ({ routeId = 'r1', range = '7d' }) => {
  const conversions = useRouteConversions('w1', routeId, range);
  return (
    <>
      <div data-testid="key-figures">
        <RouteConversionStat conversions={conversions} />
      </div>
      <RouteConversions conversions={conversions} range={range} />
    </>
  );
};

const show = (props: React.ComponentProps<typeof Route> = {}) =>
  render(
    <MemoryRouter>
      <Route {...props} />
    </MemoryRouter>
  );

const settled = async () => {
  await waitFor(() => expect(routeSummary).toHaveBeenCalled());
  await new Promise((r) => setTimeout(r, 0));
};

beforeEach(() => { routeSummary.mockReset(); });

test('asks for the route period in whole days', async () => {
  routeSummary.mockResolvedValue([]);
  show({ range: '30d' });
  await settled();
  expect(routeSummary).toHaveBeenCalledWith('w1', 'r1', periodDates(30));
});

test('an untracked route shows no conversion tile or card', async () => {
  routeSummary.mockResolvedValue([]);
  show();
  await settled();
  expect(screen.getByTestId('key-figures')).toBeEmptyDOMElement();
  expect(screen.queryByRole('region', { name: 'Conversions' })).not.toBeInTheDocument();
});

test('a covered route without conversions shows 0 and links to the setup', async () => {
  routeSummary.mockResolvedValue([item('c1', 'Purchase', { conversions: 0 })]);
  show();
  expect(await screen.findByTestId('route-conversions-total')).toHaveTextContent('0');
  expect(screen.getByRole('link', { name: /Check setup/ })).toHaveAttribute('href', '/conversions/c1/install');
  expect(screen.queryByRole('region', { name: 'Conversions' })).not.toBeInTheDocument();
});

test('12 conversions: the total, and each conversion with its change, rate and net revenue', async () => {
  routeSummary.mockResolvedValue([
    item(
      'c1',
      'Purchase',
      {
        conversions: 12,
        converting_clicks: 12,
        rate: 0.03,
        currencies: [
          { currency: 'EUR', conversions: 10, net_revenue: '240', average_value: '24', revenue_per_click: '0.6' },
          { currency: 'USD', conversions: 2, net_revenue: '0', average_value: null, revenue_per_click: null },
        ],
      },
      { conversions: 8 }
    ),
    item('c2', 'Signup', { conversions: 0 }),
  ]);
  show();
  expect(await screen.findByTestId('route-conversions-total')).toHaveTextContent('12');
  const card = screen.getByRole('region', { name: 'Conversions' });
  expect(within(card).getByRole('link', { name: 'Purchase' })).toHaveAttribute('href', '/conversions/c1/analytics');
  const row = within(card).getAllByRole('listitem').find((li) => within(li).queryByRole('link', { name: 'Purchase' }))!;
  expect(row).toHaveTextContent('12 conversions');
  expect(row).toHaveTextContent('+50% vs prior 7d');
  expect(row).toHaveTextContent('3.0% rate');
  expect(row).toHaveTextContent('€240.00 net');
  // A currency without revenue adds nothing to read.
  expect(row).not.toHaveTextContent('$');
  expect(within(card).getByRole('link', { name: 'Signup' })).toBeInTheDocument();
});

test('reports a failure in the key figures', async () => {
  routeSummary.mockRejectedValue(new Error('x'));
  show();
  expect(await screen.findByText('Conversions unavailable')).toBeInTheDocument();
});

test('keeps the previous figures, dimmed, while another route loads', async () => {
  routeSummary.mockResolvedValue([item('c1', 'Purchase', { conversions: 3 })]);
  const view = show();
  await screen.findByRole('region', { name: 'Conversions' });
  let resolve: (v: ConversionSummaryItem[]) => void = () => {};
  routeSummary.mockReturnValue(new Promise((r) => { resolve = r; }));
  view.rerender(
    <MemoryRouter>
      <Route routeId="r2" />
    </MemoryRouter>
  );
  expect(screen.getByTestId('route-conversions-body')).toHaveClass('content-refreshing');
  resolve([]);
  await waitFor(() => expect(screen.queryByRole('region', { name: 'Conversions' })).not.toBeInTheDocument());
  expect(screen.getByTestId('key-figures')).toBeEmptyDOMElement();
});
