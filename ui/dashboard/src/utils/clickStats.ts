import { BrowserStatsDto, DeviceStatsDto, GeographicStatsDto } from '../services/api';
import { getCountryDisplayName } from './countries';
import { classifyDeviceType, DEVICE_TYPE_LABELS, DeviceType } from './deviceType';

export interface NamedClicks {
  name: string;
  clicks: number;
}

/** Adds up the clicks of rows that share a name, most clicks first, keeping
 * the first `limit`. Ties keep the order of the rows. */
const topByName = <T,>(
  rows: T[],
  nameOf: (row: T) => string,
  clicksOf: (row: T) => number,
  limit: number
): NamedClicks[] => {
  const totals = new Map<string, number>();
  for (const row of rows) {
    const name = nameOf(row);
    totals.set(name, (totals.get(name) ?? 0) + clicksOf(row));
  }
  return Array.from(totals, ([name, clicks]) => ({ name, clicks }))
    .sort((a, b) => b.clicks - a.clicks)
    .slice(0, limit);
};

/** Clicks per country. The API answers per country, continent and location,
 * so one country can come in several rows: they are added up, so each country
 * is listed once. */
export const clicksByCountry = (rows: GeographicStatsDto[], limit: number): NamedClicks[] =>
  topByName(rows, (r) => getCountryDisplayName(r.country) || r.country || 'Unknown', (r) => r.total_clicks, limit);

/** Clicks per browser. The API answers per browser and version: the versions
 * of a browser are added up, so each browser is listed once. */
export const clicksByBrowser = (rows: BrowserStatsDto[], limit: number): NamedClicks[] =>
  topByName(rows, (r) => r.user_agent_family || 'Unknown', (r) => r.total_clicks, limit);

export interface DeviceTypeClicks extends NamedClicks {
  type: DeviceType;
}

/** Clicks per device type. The API answers per device model and operating
 * system: the rows of each type are added up, so each type is listed once.
 * The rows carry no browser, so Android counts as mobile. */
export const clicksByDeviceType = (rows: DeviceStatsDto[]): DeviceTypeClicks[] =>
  topByName(
    rows,
    (r) => classifyDeviceType({ os: r.os_family, device: r.device_family }),
    (r) => r.total_clicks,
    Number.MAX_SAFE_INTEGER
  ).map(({ name, clicks }) => {
    const type = name as DeviceType;
    return { type, name: DEVICE_TYPE_LABELS[type], clicks };
  });
