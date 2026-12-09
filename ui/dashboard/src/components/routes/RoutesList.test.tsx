import { render, screen, fireEvent, within } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import RoutesList, { pageWindow } from './RoutesList';
import { DEFAULT_ROUTES_QUERY, RoutesQuery } from './routeHelpers';
import { RouteClicks } from './useRoutesPage';

jest.mock('../../services/api', () => ({ apiService: {} }));

jest.mock('../../config/runtimeEnv', () => ({
  getRouteImagesBaseUrl: () => 'http://images.test',
}));

const route = (id: string, link: string, extra: any = {}): any => ({
  id,
  switch: 'main',
  link,
  dest: `https://example.com/${link}`,
  destFormat: 'Http',
  code: 0,
  ttl: 0,
  status: 'Active',
  terminal: 'External',
  domain: { id: 'd1', name: 'sho.rt' },
  properties: { routeId: id, ownerId: 'o1' },
  ...extra,
});

const longDest = `https://shop.example.com/${'category/'.repeat(35)}item`;

function renderList(props: Partial<React.ComponentProps<typeof RoutesList>> = {}) {
  const onQueryChange = jest.fn();
  const onPeriodChange = jest.fn();
  const onOpen = jest.fn();
  const onLayoutChange = jest.fn();
  const onToggleSelect = jest.fn();
  const onClearSelection = jest.fn();
  const onCompare = jest.fn();
  const utils = render(
    <MemoryRouter>
      <RoutesList
        routes={[route('r1', 'first'), route('r2', 'blocked-one', { status: 'Blocked', code: 301 })]}
        totalCount={2}
        loading={false}
        error={null}
        onRetry={jest.fn()}
        query={DEFAULT_ROUTES_QUERY}
        onQueryChange={onQueryChange}
        period="7d"
        onPeriodChange={onPeriodChange}
        clicks={{ r1: 1204 } as RouteClicks}
        iconRefreshKey={0}
        routeHref={(r) => `/routes/${r.id}`}
        onOpen={onOpen}
        actionsFor={() => []}
        createControl={<button>New route</button>}
        layout="list"
        onLayoutChange={onLayoutChange}
        selectedIds={new Set<string>()}
        onToggleSelect={onToggleSelect}
        onClearSelection={onClearSelection}
        onCompare={onCompare}
        {...props}
      />
    </MemoryRouter>
  );
  return { ...utils, onQueryChange, onPeriodChange, onOpen, onLayoutChange, onToggleSelect, onClearSelection, onCompare };
}

const cardOf = (text: string) => screen.getByText(text).closest('li') as HTMLElement;

describe('RoutesList cards', () => {
  it('shows each route as a card with short URL, destination, status and clicks', () => {
    renderList();
    expect(screen.queryByRole('table')).toBeNull();
    const card = cardOf('first');
    expect(within(card).getByText('sho.rt/first')).toBeInTheDocument();
    expect(within(card).getByText('example.com/first')).toBeInTheDocument();
    expect(within(card).getByText('Active')).toBeInTheDocument();
    expect(within(card).getByText('1,204')).toBeInTheDocument();
  });

  it('shows 0 clicks for a route without recorded clicks', () => {
    renderList();
    expect(within(cardOf('blocked-one')).getByText('0')).toBeInTheDocument();
    expect(within(cardOf('blocked-one')).getByText('Blocked')).toBeInTheDocument();
    expect(within(cardOf('blocked-one')).getByText('301')).toBeInTheDocument();
  });

  it('shows a dash when clicks failed to load', () => {
    renderList({ clicks: 'failed' });
    expect(within(cardOf('first')).getByText('–')).toBeInTheDocument();
  });

  it('drops the clicks and their period while clicks are not shown', () => {
    renderList({ clicks: null });
    expect(screen.queryByText('clicks')).toBeNull();
    expect(screen.queryByRole('group', { name: 'Clicks period' })).toBeNull();
  });

  it('keeps a long destination on one line with the full URL on hover', () => {
    renderList({ routes: [route('r1', 'first', { dest: longDest })] });
    const dest = within(cardOf('first')).getByText(longDest.replace('https://', ''));
    expect(dest).toHaveClass('rp-route-card-dest');
    expect(dest).toHaveAttribute('title', longDest);
  });

  it('opens a route from its card and links to it', () => {
    const { onOpen } = renderList();
    fireEvent.click(within(cardOf('first')).getByText('example.com/first'));
    expect(onOpen).toHaveBeenCalledWith(expect.objectContaining({ id: 'r1' }));
    expect(screen.getByRole('link', { name: 'first' })).toHaveAttribute('href', '/routes/r1');
  });

  it('says when nothing matches', () => {
    renderList({ routes: [], totalCount: 0, query: { ...DEFAULT_ROUTES_QUERY, search: 'zzz' } });
    expect(screen.getByText('No routes found')).toBeInTheDocument();
    expect(screen.getByText('Try adjusting your search or filters.')).toBeInTheDocument();
  });

  it('offers a retry when the page failed to load', () => {
    const onRetry = jest.fn();
    renderList({ error: 'Failed to load routes. Please try again.', onRetry });
    fireEvent.click(screen.getByRole('button', { name: 'Retry' }));
    expect(onRetry).toHaveBeenCalled();
    expect(screen.queryByRole('list', { name: 'Routes' })).toBeNull();
  });
});

describe('RoutesList toolbar', () => {
  it('shows the matching count in the title', () => {
    renderList({ totalCount: 142 });
    expect(screen.getByTestId('routes-count')).toHaveTextContent('142');
  });

  it('searches as the user types', () => {
    const { onQueryChange } = renderList();
    fireEvent.change(screen.getByLabelText('Search routes'), { target: { value: 'SHOP.example' } });
    expect(onQueryChange).toHaveBeenCalledWith({ search: 'SHOP.example' });
  });

  it('filters by status', () => {
    const { onQueryChange } = renderList();
    fireEvent.click(screen.getByRole('button', { name: /All statuses/ }));
    fireEvent.click(screen.getByRole('button', { name: 'Blocked' }));
    expect(onQueryChange).toHaveBeenCalledWith({ status: 'blocked' });
  });

  it('offers Newest, Oldest and Link A–Z and no clicks order', () => {
    const { onQueryChange } = renderList();
    fireEvent.click(screen.getByRole('button', { name: /Newest/ }));
    const options = ['Newest', 'Oldest', 'Link A–Z'].map((name) => screen.getAllByRole('button', { name })[0]);
    expect(options).toHaveLength(3);
    expect(screen.queryByRole('button', { name: /clicks/i })).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: 'Link A–Z' }));
    expect(onQueryChange).toHaveBeenCalledWith({ sort: 'link_asc' });
  });

  it('changes the clicks period', () => {
    const { onPeriodChange } = renderList();
    fireEvent.click(within(screen.getByRole('group', { name: 'Clicks period' })).getByRole('button', { name: '30D' }));
    expect(onPeriodChange).toHaveBeenCalledWith('30d');
  });
});

describe('RoutesList pagination', () => {
  it('shows the first 50 of 142 and offers the other pages', () => {
    const { onQueryChange } = renderList({ totalCount: 142 });
    expect(screen.getByTestId('routes-range')).toHaveTextContent('1–50 of 142');
    expect(screen.getByRole('button', { name: 'Previous page' })).toBeDisabled();
    fireEvent.click(screen.getByRole('button', { name: 'Page 3' }));
    expect(onQueryChange).toHaveBeenCalledWith({ page: 3 });
    fireEvent.click(screen.getByRole('button', { name: 'Next page' }));
    expect(onQueryChange).toHaveBeenCalledWith({ page: 2 });
  });

  it('shows routes 101–142 on the last page', () => {
    renderList({ totalCount: 142, query: { ...DEFAULT_ROUTES_QUERY, page: 3 } as RoutesQuery });
    expect(screen.getByTestId('routes-range')).toHaveTextContent('101–142 of 142');
    expect(screen.getByRole('button', { name: 'Next page' })).toBeDisabled();
    expect(screen.getByRole('button', { name: 'Page 3' })).toHaveAttribute('aria-current', 'page');
  });

  it('shows no page controls when everything fits on one page', () => {
    renderList({ totalCount: 2 });
    expect(screen.getByTestId('routes-range')).toHaveTextContent('1–2 of 2');
    expect(screen.queryByRole('button', { name: 'Next page' })).toBeNull();
  });

  it('elides distant pages', () => {
    expect(pageWindow(1, 3)).toEqual([1, 2, 3]);
    expect(pageWindow(5, 20)).toEqual([1, null, 4, 5, 6, null, 20]);
    expect(pageWindow(1, 20)).toEqual([1, 2, null, 20]);
  });
});

describe('RoutesList layouts', () => {
  it('lays the same cards out in columns in the grid layout', () => {
    renderList({ layout: 'grid' });
    const list = screen.getByRole('list', { name: 'Routes' });
    expect(list).toHaveClass('rp-cards-grid');
    expect(within(list).getAllByRole('listitem')).toHaveLength(2);
    expect(within(cardOf('first')).getByText('1,204')).toBeInTheDocument();
  });

  it('marks the current layout and switches to the other', () => {
    const { onLayoutChange } = renderList({ layout: 'list' });
    expect(screen.getByRole('list', { name: 'Routes' })).not.toHaveClass('rp-cards-grid');
    const group = screen.getByRole('group', { name: 'Layout' });
    expect(within(group).getByRole('button', { name: 'List' })).toHaveAttribute('aria-pressed', 'true');
    fireEvent.click(within(group).getByRole('button', { name: 'Grid' }));
    expect(onLayoutChange).toHaveBeenCalledWith('grid');
  });
});

describe('RoutesList selection', () => {
  it('puts a checkbox first on each card that selects without opening', () => {
    const { onToggleSelect, onOpen } = renderList();
    const box = within(cardOf('first')).getByRole('checkbox', { name: 'Select first' });
    // Before everything else on the card, starting with the link.
    const link = within(cardOf('first')).getByRole('link', { name: 'first' });
    expect(box.compareDocumentPosition(link) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(box).not.toBeChecked();
    fireEvent.click(box);
    expect(onToggleSelect).toHaveBeenCalledWith(expect.objectContaining({ id: 'r1' }));
    expect(onOpen).not.toHaveBeenCalled();
  });

  it('ticks the selected routes', () => {
    renderList({ selectedIds: new Set(['r2']) });
    expect(screen.getByRole('checkbox', { name: 'Select first' })).not.toBeChecked();
    expect(screen.getByRole('checkbox', { name: 'Select blocked-one' })).toBeChecked();
    expect(cardOf('blocked-one')).toHaveClass('selected');
  });

  it('shows no selection bar when nothing is selected', () => {
    renderList();
    expect(screen.queryByRole('group', { name: 'Selected routes' })).toBeNull();
  });

  it('shows the count and Clear, but no Compare, for one route', () => {
    const { onClearSelection } = renderList({ selectedIds: new Set(['r1']) });
    const bar = screen.getByRole('group', { name: 'Selected routes' });
    expect(within(bar).getByText('1 selected')).toBeInTheDocument();
    expect(within(bar).queryByRole('button', { name: /Compare/ })).toBeNull();
    fireEvent.click(within(bar).getByRole('button', { name: /Clear/ }));
    expect(onClearSelection).toHaveBeenCalled();
  });

  it('offers Compare from two routes', () => {
    const { onCompare } = renderList({ selectedIds: new Set(['r1', 'r9']) });
    const bar = screen.getByRole('group', { name: 'Selected routes' });
    expect(within(bar).getByText('2 selected')).toBeInTheDocument();
    fireEvent.click(within(bar).getByRole('button', { name: /Compare/ }));
    expect(onCompare).toHaveBeenCalled();
  });
});
