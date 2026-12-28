import type { Mock } from 'vitest';
import { render, screen, waitFor, within } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import ConversionsTile from './ConversionsTile';
import { ConversionsOffer, WorkspaceConversionStats } from './ConversionStats';
import { useWorkspaceConversions } from './useConversions';
import { apiService, WorkspaceConversionSummary } from '../../services/api';

vi.mock('../../services/api', () => ({
  apiService: { conversions: { workspaceSummary: vi.fn() } },
}));

const workspaceSummary = apiService.conversions.workspaceSummary as Mock;

const item = (id: string, name: string, conversions: number, rate: number | null) => ({
  conversion: { id, name, status: 'Active', currency: 'EUR' },
  summary: {
    current: { conversions, clicks: 0, converting_clicks: 0, rate, currencies: [], unattributed: 0 },
    previous: { conversions: 0, clicks: 0, converting_clicks: 0, rate: null, currencies: [], unattributed: 0 },
    incomplete_from: '2026-03-01',
  },
});

/** The Dashboard's conversion pieces: key figures, the offer and the card. */
const Dashboard: React.FC<{ canManage: boolean }> = ({ canManage }) => {
  const conversions = useWorkspaceConversions('w1', '2026-03-01', '2026-03-07');
  return (
    <>
      <div data-testid="key-figures">
        <WorkspaceConversionStats conversions={conversions} periodLabel="7d" />
      </div>
      <ConversionsOffer conversions={conversions} canManage={canManage} />
      <ConversionsTile conversions={conversions} />
    </>
  );
};

const show = (canManage = true) =>
  render(
    <MemoryRouter>
      <Dashboard canManage={canManage} />
    </MemoryRouter>
  );

const none: WorkspaceConversionSummary = {
  current: { conversions: 0, revenue: {} },
  previous: { conversions: 0, revenue: {} },
  items: [],
};

/** Lets the summary request settle. */
const settled = async () => {
  await waitFor(() => expect(workspaceSummary).toHaveBeenCalled());
  await new Promise((r) => setTimeout(r, 0));
};

beforeEach(() => { vi.clearAllMocks(); });

test('12 conversions: key figures with revenue per currency, and the busiest conversions', async () => {
  workspaceSummary.mockResolvedValue({
    current: { conversions: 12, revenue: { EUR: '300.5', USD: '20' } },
    previous: { conversions: 6, revenue: {} },
    items: [item('a', 'Signup', 2, 0.1), item('b', 'Purchase', 10, 0.05)],
  });
  show();
  expect(await screen.findByTestId('dashboard-conversions')).toHaveTextContent('12');
  const figures = screen.getByTestId('key-figures');
  expect(within(figures).getByText('+100% vs prior 7d')).toBeInTheDocument();
  expect(within(figures).getByText('€300.50')).toBeInTheDocument();
  expect(within(figures).getByText('$20.00')).toBeInTheDocument();
  const card = screen.getByRole('region', { name: 'Conversions' });
  const links = within(card).getAllByRole('link').filter((l) => l.getAttribute('href')?.startsWith('/conversions/'));
  expect(links.map((l) => l.textContent)).toEqual(['Purchase', 'Signup']);
  expect(workspaceSummary).toHaveBeenCalledWith('w1', { from: '2026-03-01', to: '2026-03-07' });
});

test('none in the period: a tile at 0 and no card', async () => {
  workspaceSummary.mockResolvedValue({ ...none, items: [item('a', 'Signup', 0, null)] });
  show();
  expect(await screen.findByTestId('dashboard-conversions')).toHaveTextContent('0');
  expect(screen.queryByRole('region', { name: 'Conversions' })).not.toBeInTheDocument();
});

test('none defined: one line offers to create one, without a tile or card', async () => {
  workspaceSummary.mockResolvedValue(none);
  show();
  expect(await screen.findByRole('link', { name: 'Create a conversion' })).toHaveAttribute('href', '/conversions/new');
  expect(screen.queryByTestId('dashboard-conversions')).not.toBeInTheDocument();
  expect(screen.queryByRole('region', { name: 'Conversions' })).not.toBeInTheDocument();
});

test('none defined, for a member who cannot create one: nothing at all', async () => {
  workspaceSummary.mockResolvedValue(none);
  show(false);
  await settled();
  expect(screen.getByTestId('key-figures')).toBeEmptyDOMElement();
  expect(screen.queryByRole('link')).not.toBeInTheDocument();
});

test('says so when the figures are unavailable', async () => {
  workspaceSummary.mockRejectedValue(new Error('down'));
  show();
  expect(await screen.findByText('Conversions unavailable')).toBeInTheDocument();
  expect(screen.queryByRole('region', { name: 'Conversions' })).not.toBeInTheDocument();
});
