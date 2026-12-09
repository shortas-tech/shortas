import { clicksByBrowser, clicksByCountry } from './clickStats';

const geo = (country: string, location: string, total_clicks: number) => ({
  country,
  continent: 'EU',
  location,
  total_clicks,
  unique_clicks: total_clicks,
  unique_ips: total_clicks,
});

const browser = (user_agent_family: string, user_agent_version: string, total_clicks: number) => ({
  user_agent_family,
  user_agent_version,
  total_clicks,
  unique_clicks: total_clicks,
});

describe('clicksByCountry', () => {
  it('lists a country once, with the clicks of all its locations', () => {
    const rows = [geo('de', 'Berlin', 5), geo('fr', 'Paris', 7), geo('de', 'Munich', 4), geo('DE', 'Hamburg', 1)];
    expect(clicksByCountry(rows, 10)).toEqual([
      { name: 'Germany', clicks: 10 },
      { name: 'France', clicks: 7 },
    ]);
  });

  it('keeps the countries with the most clicks', () => {
    const rows = [geo('us', 'a', 1), geo('fr', 'b', 3), geo('us', 'c', 3), geo('de', 'd', 2)];
    expect(clicksByCountry(rows, 2)).toEqual([
      { name: 'United States', clicks: 4 },
      { name: 'France', clicks: 3 },
    ]);
  });

  it('names a missing country Unknown', () => {
    expect(clicksByCountry([geo('', 'x', 2)], 10)).toEqual([{ name: 'Unknown', clicks: 2 }]);
  });
});

describe('clicksByBrowser', () => {
  it('lists a browser once, with the clicks of all its versions', () => {
    const rows = [browser('Chrome', '120', 6), browser('Firefox', '121', 5), browser('Chrome', '119', 2)];
    expect(clicksByBrowser(rows, 8)).toEqual([
      { name: 'Chrome', clicks: 8 },
      { name: 'Firefox', clicks: 5 },
    ]);
  });
});
