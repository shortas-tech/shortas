import { fireEvent, render, screen, within } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import TopRoutes from './TopRoutes';
import { RoutePerformanceDto } from '../../services/api';

const route = (route_id: string, domain: string | null, path: string | null, total_clicks: number, bot_clicks = 0) =>
  ({
    route_id,
    route_name: path,
    route_domain_name: domain,
    total_clicks,
    unique_visitors: 1,
    human_clicks: 1,
    bot_clicks,
    countries_reached: 1,
    device_types: 1,
  }) as RoutePerformanceDto;

const show = (...routes: RoutePerformanceDto[]) =>
  render(<MemoryRouter><TopRoutes routes={routes} /></MemoryRouter>);

const names = () => within(screen.getByRole('table')).getAllByRole('link').map((a) => a.textContent);

describe('TopRoutes', () => {
  it('shows each route as one address that opens its analytics', () => {
    show(route('r1', 'go.acme.com', '/spring-sale', 5));
    expect(screen.getByRole('link', { name: 'go.acme.com/spring-sale' })).toHaveAttribute('href', '/routes/r1');
    const headings = screen.getAllByRole('columnheader').map((h) => h.textContent);
    expect(headings.slice(0, 3)).toEqual(['#', 'Route', 'Clicks']);
  });

  it('tells the same path on two domains apart', () => {
    show(route('r1', 'go.acme.com', 'sale', 5), route('r2', 'links.acme.com', 'sale', 4));
    expect(names()).toEqual(['go.acme.com/sale', 'links.acme.com/sale']);
  });

  it('shows what is known of an incomplete address', () => {
    show(route('r1', null, 'sale', 5), route('r2', null, null, 4));
    expect(names()).toEqual(['sale', 'Unknown route']);
  });

  it('sorts by the chosen column', () => {
    show(route('r1', 'a.example', 'one', 5, 1), route('r2', 'a.example', 'two', 4, 3));
    fireEvent.click(screen.getByRole('button', { name: 'Sort by Bot' }));
    expect(names()).toEqual(['a.example/two', 'a.example/one']);
  });
});
