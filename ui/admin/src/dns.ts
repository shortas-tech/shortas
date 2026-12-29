import { AdminDomain, DnsStatus } from './api';

export const DNS_LABELS: Record<DnsStatus, string> = {
  verified: 'DNS verified',
  failed: 'DNS check failed',
  pending: 'DNS check pending',
  shared: 'Shared, DNS not checked',
};

/** As the customer dashboard words them (`Domains.tsx`). */
const REASONS: Record<string, string> = {
  not_checked: 'Verification pending',
  txt_record_valid: 'TXT record verified',
  txt_record_missing: 'TXT record not found',
  txt_record_mismatch: 'TXT record value incorrect',
  a_record_valid: 'A record verified',
  a_record_invalid: 'Domain points to another address',
  a_record_missing: "Domain doesn't point to our servers yet",
  aaaa_record_invalid: 'AAAA record points to wrong IP',
  dns_timeout: 'DNS lookup timed out',
};

/** A reason in words; one the panel doesn't know is shown as it is. */
export const dnsReason = (reason: string): string =>
  REASONS[reason] ?? reason.replace(/^dns_error:?\s*/, (_, at, all) => (all.trim() === 'dns_error' ? 'DNS error' : 'DNS error: '));

/** The verification service looks for due domains every minute. */
const LATE_MS = 5 * 60_000;

/** When the next DNS check is due, and whether it is late. */
export function nextCheck(domain: Pick<AdminDomain, 'next_check_at'>, now = Date.now()): { text: string; late: boolean } {
  if (!domain.next_check_at) return { text: 'Unknown', late: false };
  const at = new Date(domain.next_check_at);
  const ms = at.getTime() - now;
  if (ms < -LATE_MS) return { text: `Overdue since ${at.toLocaleString()}`, late: true };
  if (ms <= 0) return { text: 'Due now', late: false };
  const minutes = Math.ceil(ms / 60_000);
  return { text: `In ${minutes} ${minutes === 1 ? 'minute' : 'minutes'}`, late: false };
}
