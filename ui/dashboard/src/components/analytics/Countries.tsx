import React from 'react';
import { getCountryTopologyKey } from '../../utils/countries';
import LedgerSection from '../LedgerSection';
import WorldMap from '../WorldMap';
import './ClickInsights.css';

export interface CountryClicks {
  name: string;
  clicks: number;
}

interface CountriesProps {
  countries: CountryClicks[];
  /** Every click of the period, which the shares are of. */
  totalClicks: number;
  /** The country the pointer is on, in the list or on the map. */
  highlighted: string | null;
  onHighlight: (countryKey: string | null) => void;
}

const share = (clicks: number, total: number) => (total > 0 ? (clicks / total) * 100 : 0);

/** The countries with the most clicks. */
export const TopCountries: React.FC<CountriesProps> = ({ countries, totalClicks, highlighted, onHighlight }) => (
  <LedgerSection title="Top Countries" summary="By click volume" label="Top countries">
    {countries.length === 0 ? (
      <p className="ledger-empty">No geographic data</p>
    ) : (
      <div className="ci-bars" role="list" aria-label="Top countries">
        {countries.map(({ name, clicks }, index) => {
          const key = getCountryTopologyKey(name);
          const percentage = Math.round(share(clicks, totalClicks));
          return (
            <div
              key={name}
              className={`ci-bar-row${highlighted === key ? ' highlighted' : ''}`}
              role="listitem"
              onMouseEnter={() => onHighlight(key)}
              onMouseLeave={() => onHighlight(null)}
            >
              <span className="ci-bar-icon">{index + 1}</span>
              <span className="ci-bar-name" title={name}>{name}</span>
              <div className="ci-bar">
                <div className="ci-bar-fill" style={{ width: `${share(clicks, Math.max(...countries.map((c) => c.clicks)))}%` }} />
              </div>
              <span className="ci-bar-value">{clicks.toLocaleString()}</span>
              <span className="ci-bar-pct">{percentage}%</span>
            </div>
          );
        })}
      </div>
    )}
  </LedgerSection>
);

/** Clicks per country on the world map. */
export const GeographicDistribution: React.FC<CountriesProps> = ({ countries, totalClicks, highlighted, onHighlight }) => (
  <LedgerSection
    title="Geographic Distribution"
    summary="Point at a country or a Top Countries row to see its clicks"
    label="Geographic distribution"
    controls={
      <div className="ci-map-legend" aria-hidden="true">
        <span>Low</span>
        {['var(--map-1)', 'var(--map-2)', 'var(--map-3)', 'var(--map-4)', 'var(--map-5)'].map((color) => (
          <span key={color} className="ci-map-swatch" style={{ background: color }} />
        ))}
        <span>High</span>
      </div>
    }
  >
    <div className="ledger-body">
      <WorldMap
        data={countries.map(({ name, clicks }) => ({
          name,
          clicks,
          percentage: parseFloat(share(clicks, totalClicks).toFixed(2)),
        }))}
        height={380}
        highlightedCountry={highlighted}
        onCountryHover={onHighlight}
      />
    </div>
  </LedgerSection>
);
