import React, { useCallback, useEffect, useRef, useState } from 'react';
import { apiService, ConversionDto, ConversionLogItem } from '../../services/api';
import LedgerSection, { LoadError } from '../LedgerSection';
import LoadingSpinner from '../LoadingSpinner';
import RefreshButton from '../RefreshButton';

const PAGE = 50;

const STATUS: Record<string, string> = {
  attributed: ' good',
  refunded: ' info',
  pending: ' wait',
  rejected: ' bad',
  invalid: ' bad',
};

const capital = (word: string) => word.charAt(0).toUpperCase() + word.slice(1);

const REASONS: Record<string, string> = {
  no_click_id: 'No click ID',
  click_not_found: 'Click not found',
  click_not_trackable: 'Click was not trackable',
  click_not_eligible: 'Click cannot be used',
  route_not_covered: 'Route is not covered',
  before_click: 'Before the click',
  outside_window: 'After the attribution window',
  not_active: 'Conversion was not active',
  origin_not_allowed: 'Origin is not allowed',
  invalid: 'Invalid',
  original_not_found: 'Refunded event not found',
  currency_mismatch: 'Other currency than the refunded event',
  exceeds_original: 'More than was left to refund',
};

function reason(item: ConversionLogItem): string {
  if (item.status === 'pending') return 'Waiting for its click, up to 15 minutes';
  if (item.reason === 'invalid' && item.field) return `Invalid ${item.field}`;
  return REASONS[item.reason] ?? item.reason;
}

function value(item: ConversionLogItem): string {
  if (!item.value) return '';
  const text = `${item.kind === 'refund' ? '-' : ''}${item.value} ${item.currency}`;
  return item.applied && Number(item.applied) !== Number(item.value) ? `${text} (${item.applied} applied)` : text;
}

const EventLog: React.FC<{ conversion: ConversionDto }> = ({ conversion }) => {
  const { workspace_id: workspaceId, id } = conversion;
  const [items, setItems] = useState<ConversionLogItem[] | null>(null);
  const [hasMore, setHasMore] = useState(false);
  const [error, setError] = useState(false);
  const [busy, setBusy] = useState(false);
  // Only the latest request may change the list.
  const latest = useRef(0);

  const load = useCallback(async (offset: number) => {
    const request = ++latest.current;
    setBusy(true);
    try {
      const log = await apiService.conversions.events(workspaceId, id, PAGE, offset);
      if (request !== latest.current) return;
      setItems((previous) => {
        if (!offset || !previous) return log.items;
        // Events arriving meanwhile shift the pages.
        const seen = new Set(previous.map((i) => i.id));
        return [...previous, ...log.items.filter((i) => !seen.has(i.id))];
      });
      setHasMore(log.has_more);
      setError(false);
    } catch (err) {
      if (request !== latest.current) return;
      console.error('Failed to load events:', err);
      setError(true);
    } finally {
      if (request === latest.current) setBusy(false);
    }
  }, [workspaceId, id]);

  useEffect(() => {
    load(0);
    return () => {
      latest.current += 1;
    };
  }, [load]);

  const stepName = (key: string) =>
    [...conversion.steps, ...conversion.archived_steps].find((s) => s.key === key)?.name ?? key;

  if (!items) {
    return error
      ? <LoadError title="Error Loading Events" message="Failed to load events." onRetry={() => load(0)} />
      : <LoadingSpinner message="Loading events..." />;
  }

  return (
    <LedgerSection
      title="Events"
      summary="Rejected events are kept for 30 days."
      controls={<RefreshButton onClick={() => load(0)} loading={busy} label="Refresh events" />}
      busy={busy}
    >
      {error && <div className="alert alert-error" role="alert">Failed to load events.</div>}
      {items.length === 0 ? (
        <div className="ledger-empty">No events yet</div>
      ) : (
        <table className="ledger-table cv-log" role="table">
          <thead>
            <tr role="row">
              <th role="columnheader">Received</th>
              <th role="columnheader">Step</th>
              <th role="columnheader">Status</th>
              <th role="columnheader">Reason</th>
              <th role="columnheader" className="num">Value</th>
              <th role="columnheader">Source</th>
              <th role="columnheader">Reference</th>
            </tr>
          </thead>
          <tbody>
            {items.map((item) => (
              <tr key={item.id} role="row">
                <td role="cell" className="cv-log-time" title={item.received_at}>{new Date(item.received_at).toLocaleString()}</td>
                <td role="cell" className="cv-log-step">{item.kind === 'refund' ? 'Refund' : stepName(item.step)}</td>
                <td role="cell" className="cv-log-status">
                  <span className="cv-badges">
                    <span className={`status-label${STATUS[item.status] ?? ''}`}>{capital(item.status)}</span>
                    {item.test && <span className="status-label info">Test</span>}
                  </span>
                </td>
                <td role="cell" className="cv-log-reason">{reason(item)}</td>
                <td role="cell" className="num cv-log-value">{value(item)}</td>
                <td role="cell" className="cv-log-source">{item.source}</td>
                <td role="cell" className="cv-log-ref address">{item.external_id || item.click_id}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {hasMore && (
        <button type="button" className="btn btn-outline cv-more" disabled={busy} onClick={() => load(items.length)}>
          Load more
        </button>
      )}
    </LedgerSection>
  );
};

export default EventLog;
