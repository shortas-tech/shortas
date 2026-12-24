import React, { useMemo, useState } from 'react';
import { Link } from 'react-router-dom';
import { ArrowDown, ArrowUp, ArrowUpDown } from 'lucide-react';
import { RoutePerformanceDto } from '../../services/api';
import { routeAddress } from '../../utils/routeAddress';
import Address from '../Address';
import LedgerSection from '../LedgerSection';
import './TopRoutes.css';

type SortKey = 'total_clicks' | 'unique_visitors' | 'human_clicks' | 'bot_clicks' | 'countries_reached' | 'device_types';

const COLUMNS: [SortKey, string][] = [
  ['total_clicks', 'Clicks'],
  ['unique_visitors', 'Sessions'],
  ['human_clicks', 'Human'],
  ['bot_clicks', 'Bot'],
  ['countries_reached', 'Countries'],
  ['device_types', 'Devices'],
];

const SHOWN = 5;

/**
 * The best routes by any figure. On phones each row is an address with its
 * clicks, and the other figures below; a list chooses the order instead of
 * the column headings. The roles keep it a table when CSS lays it out so.
 */
const TopRoutes: React.FC<{ routes: RoutePerformanceDto[] }> = ({ routes }) => {
  const [sort, setSort] = useState<{ key: SortKey; dir: 'asc' | 'desc' }>({ key: 'total_clicks', dir: 'desc' });
  const top = useMemo(() => {
    const direction = sort.dir === 'desc' ? -1 : 1;
    return [...routes].sort((a, b) => direction * ((a[sort.key] ?? 0) - (b[sort.key] ?? 0))).slice(0, SHOWN);
  }, [routes, sort]);
  const max = Math.max(1, ...routes.map((r) => r.total_clicks));

  const sortBy = (key: SortKey) =>
    setSort((s) => (s.key === key ? { key, dir: s.dir === 'desc' ? 'asc' : 'desc' } : { key, dir: 'desc' }));

  return (
    <LedgerSection
      title="Top Performing Routes"
      summary="The five best routes by the chosen column"
      label="Top performing routes"
      controls={routes.length > 0 && <Link to="/routes">View all routes</Link>}
    >
      {top.length === 0 ? (
        <p className="ledger-empty">No route performance data for the selected period yet.</p>
      ) : (
        <div className="tr">
          <label className="tr-sort">
            Sort by
            <select
              className="form-control"
              value={sort.key}
              onChange={(e) => setSort({ key: e.target.value as SortKey, dir: 'desc' })}
            >
              {COLUMNS.map(([key, label]) => <option key={key} value={key}>{label}</option>)}
            </select>
          </label>
          <table className="ledger-table tr-table" role="table">
            <thead>
              <tr role="row">
                <th role="columnheader">#</th>
                <th role="columnheader">Route</th>
                {COLUMNS.map(([key, label]) => {
                  const active = sort.key === key;
                  const Icon = !active ? ArrowUpDown : sort.dir === 'desc' ? ArrowDown : ArrowUp;
                  return (
                    <th
                      key={key}
                      role="columnheader"
                      className="num"
                      aria-sort={active ? (sort.dir === 'desc' ? 'descending' : 'ascending') : undefined}
                    >
                      <button
                        type="button"
                        className={`sort-btn${active ? ' active' : ''}`}
                        onClick={() => sortBy(key)}
                        aria-label={`Sort by ${label}`}
                      >
                        {label}
                        <Icon size={12} aria-hidden="true" />
                      </button>
                    </th>
                  );
                })}
              </tr>
            </thead>
            <tbody>
              {top.map((route, index) => {
                const address = routeAddress(route.route_domain_name, route.route_name);
                return (
                <tr key={route.route_id} role="row">
                  <td role="cell" className="tr-rank">{index + 1}</td>
                  <td role="cell" className="tr-name">
                    <Link
                      className="ledger-name"
                      to={`/routes/${encodeURIComponent(route.route_id)}`}
                      aria-label={address.full || undefined}
                    >
                      <Address address={address} />
                    </Link>
                  </td>
                  <td role="cell" className="num tr-clicks">
                    <span className="tr-bar" aria-hidden="true">
                      <span style={{ width: `${Math.max(4, (route.total_clicks / max) * 100)}%` }} />
                    </span>
                    <strong>{route.total_clicks.toLocaleString()}</strong>
                  </td>
                  {COLUMNS.slice(1).map(([key, label]) => (
                    <td key={key} role="cell" className="num tr-more" data-label={label.toLowerCase()}>
                      {(route[key] ?? 0).toLocaleString()}
                    </td>
                  ))}
                </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}
    </LedgerSection>
  );
};

export default TopRoutes;
