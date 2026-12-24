import { getCountryDisplayName, getCountryTopologyKey, placeLabel } from './countries';
import worldTopology from '../data/world-110m.json';

describe('getCountryDisplayName', () => {
  it('maps a known lowercase ISO code to its display name', () => {
    expect(getCountryDisplayName('us')).toBe('United States');
  });

  it('is case-insensitive for ISO codes', () => {
    expect(getCountryDisplayName('US')).toBe('United States');
  });

  it('falls back to uppercased input for an unknown 2-letter code', () => {
    expect(getCountryDisplayName('zz')).toBe('ZZ');
  });

  it('returns a trimmed non-ISO value as-is', () => {
    expect(getCountryDisplayName('  United States  ')).toBe('United States');
  });

  it('returns an empty string for empty/undefined-ish input', () => {
    expect(getCountryDisplayName('')).toBe('');
  });

  it.each([
    ['sg', 'Singapore'],
    ['TW', 'Taiwan'],
    ['cy', 'Cyprus'],
    ['hk', 'Hong Kong'],
    ['mo', 'Macao'],
    ['bh', 'Bahrain'],
    ['bt', 'Bhutan'],
  ])('names %s as %s', (code, name) => {
    expect(getCountryDisplayName(code)).toBe(name);
  });

  it("keeps our own name where the browser's differs", () => {
    expect(getCountryDisplayName('cd')).toBe('Democratic Republic of the Congo');
    expect(getCountryDisplayName('mm')).toBe('Myanmar');
  });

  it('shows the code when the browser cannot name countries, or it is not a code', () => {
    expect(getCountryDisplayName('1x')).toBe('1X');
    const original = Intl.DisplayNames;
    (Intl as any).DisplayNames = undefined;
    try {
      expect(getCountryDisplayName('sg')).toBe('SG');
      expect(getCountryDisplayName('de')).toBe('Germany');
    } finally {
      (Intl as any).DisplayNames = original;
    }
  });
});

describe('placeLabel', () => {
  it.each([
    ['de', 'Berlin', 'Germany, Berlin'],
    ['gb', '', 'United Kingdom'],
    ['gb', null, 'United Kingdom'],
    ['gb', 'Unknown', 'United Kingdom'],
    [null, null, 'Unknown'],
    ['unknown', 'Unknown', 'Unknown'],
    [null, 'Berlin', 'Unknown, Berlin'],
  ])('shows %s and %s as "%s"', (country, location, shown) => {
    expect(placeLabel(country, location)).toBe(shown);
  });
});

describe('getCountryTopologyKey', () => {
  it('maps a known ISO code to its topology key', () => {
    expect(getCountryTopologyKey('us')).toBe('united states of america');
  });

  it('is case-insensitive for ISO codes', () => {
    expect(getCountryTopologyKey('US')).toBe('united states of america');
  });

  it('normalizes a known alternate country name via API_TO_TOPOLOGY', () => {
    expect(getCountryTopologyKey('Russian Federation')).toBe('russia');
  });

  it('lowercases and trims an unrecognized name', () => {
    expect(getCountryTopologyKey('  Narnia  ')).toBe('narnia');
  });

  it('returns an empty string for empty input', () => {
    expect(getCountryTopologyKey('')).toBe('');
  });

  // Every country the map draws, found by its code and by the name we show for it.
  it('finds the shape of countries named by the browser', () => {
    const shapes = new Set(
      (worldTopology as any).objects.countries.geometries.map((g: any) => getCountryTopologyKey(g.properties.name))
    );
    for (const code of ['tw', 'cy', 'fk', 'tf', 'gl', 'nc', 'xk', 'cd', 'us', 'mk']) {
      expect([code, shapes.has(getCountryTopologyKey(code))]).toEqual([code, true]);
      expect([code, shapes.has(getCountryTopologyKey(getCountryDisplayName(code)))]).toEqual([code, true]);
    }
  });

  it('does not take Bahrain for Bhutan', () => {
    expect(getCountryTopologyKey('bh')).toBe('bahrain');
    expect(getCountryTopologyKey('bt')).toBe('bhutan');
  });
});
