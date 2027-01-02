import React, { useState, useRef, useCallback, useMemo } from 'react';
import {
  ComposableMap,
  Geographies,
  Geography,
} from 'react-simple-maps';
import worldTopology from '../data/world-110m.json';
import { getCountryTopologyKey } from '../utils/countries';
import './WorldMap.css';

interface CountryData {
  name: string;
  clicks: number;
  percentage: number;
}

interface WorldMapProps {
  data: CountryData[];
  /** Maximum rendered height in px. The map otherwise scales with its
   *  container's width at the projection's 2:1 aspect ratio. */
  height?: number;
  /** What the values count, in the tooltip. */
  valueLabel?: string;
  /** Optional country name (code or label) highlighted from an adjacent list. */
  highlightedCountry?: string | null;
  /** Optional callback fired when the user hovers/leaves a country on the map. */
  onCountryHover?: (countryKey: string | null) => void;
}

/** The ComposableMap viewBox below is 800x400. */
const MAP_ASPECT_RATIO = '2 / 1';
const TOOLTIP_INSET = 10;

/**
 * Place the tooltip in the quadrant opposite the pointer so it never covers
 * the hovered country, using the container's measured size (not the height
 * prop, which is only a maximum).
 */
export function getTooltipPlacement(
  pointer: { x: number; y: number },
  container: { width: number; height: number }
): React.CSSProperties {
  const inRightHalf = pointer.x > container.width / 2;
  const inBottomHalf = pointer.y > container.height / 2;
  return {
    left: inRightHalf ? TOOLTIP_INSET : 'auto',
    right: inRightHalf ? 'auto' : TOOLTIP_INSET,
    top: inBottomHalf ? TOOLTIP_INSET : 'auto',
    bottom: inBottomHalf ? 'auto' : TOOLTIP_INSET,
  };
}

/** Key for map lookup: topology name (lowercase). Uses shared country util. */
function dataKeyForTopology(item: CountryData): string {
  return getCountryTopologyKey(item.name);
}

const WorldMap: React.FC<WorldMapProps> = ({
  data,
  height = 400,
  valueLabel = 'Clicks',
  highlightedCountry = null,
  onCountryHover,
}) => {
  const [hoveredCountry, setHoveredCountry] = useState<string | null>(null);
  const [mousePosition, setMousePosition] = useState<{ x: number; y: number } | null>(null);
  const containerRef = useRef<HTMLDivElement>(null);
  const highlightedKey = useMemo(
    () => (highlightedCountry ? getCountryTopologyKey(highlightedCountry) : null),
    [highlightedCountry]
  );

  // Key by topology name (lowercase) so geography lookups match. Resolves ISO codes from API.
  const countryDataMap = useMemo(
    () => new Map(data.map(item => [dataKeyForTopology(item), item])),
    [data]
  );

  const getCountryColor = useCallback((countryName: string) => {
    const match = countryDataMap.get(getCountryTopologyKey(countryName));
    if (!match) return 'var(--bg-tertiary)';

    const maxClicks = Math.max(...data.map(d => d.clicks));
    const intensity = match.clicks / maxClicks;

    if (intensity > 0.8) return 'var(--map-5)';
    if (intensity > 0.6) return 'var(--map-4)';
    if (intensity > 0.4) return 'var(--map-3)';
    if (intensity > 0.2) return 'var(--map-2)';
    return 'var(--map-1)';
  }, [countryDataMap, data]);

  return (
    <div
      ref={containerRef}
      className="world-map-container"
      style={{ width: '100%', aspectRatio: MAP_ASPECT_RATIO, maxHeight: `${height}px`, position: 'relative' }}
    >
      <ComposableMap
        projection="geoEqualEarth"
        projectionConfig={{ scale: 160 }}
        width={800}
        height={400}
        style={{ width: '100%', height: '100%' }}
      >
        <Geographies geography={worldTopology as any}>
          {({ geographies }) =>
            geographies.map((geo) => {
              const countryName = geo.properties?.name || '';
              const geoKey = getCountryTopologyKey(countryName);
              const isHighlighted = !!highlightedKey && geoKey === highlightedKey;
              return (
                <Geography
                  key={geo.rsmKey}
                  geography={geo}
                  // Only hovering does anything; the countries are listed beside the map.
                  tabIndex={-1}
                  onMouseEnter={(event) => {
                    setHoveredCountry(countryName);
                    onCountryHover?.(geoKey);
                    const rect = containerRef.current?.getBoundingClientRect();
                    if (rect) {
                      setMousePosition({
                        x: event.clientX - rect.left,
                        y: event.clientY - rect.top,
                      });
                    }
                  }}
                  onMouseLeave={() => {
                    setHoveredCountry(null);
                    onCountryHover?.(null);
                    setMousePosition(null);
                  }}
                  className={`world-map-country${isHighlighted ? ' highlighted' : ''}`}
                  style={{ '--country-fill': getCountryColor(countryName) } as React.CSSProperties}
                />
              );
            })
          }
        </Geographies>
      </ComposableMap>

      {hoveredCountry && mousePosition && (
        <div
          style={{
            position: 'absolute',
            ...getTooltipPlacement(mousePosition, {
              width: containerRef.current?.clientWidth ?? 0,
              height: containerRef.current?.clientHeight ?? 0,
            }),
            zIndex: 1000,
            backgroundColor: 'var(--bg-elevated)',
            border: '1px solid var(--border-primary)',
            borderRadius: 'var(--radius-lg)',
            padding: '0.75rem 0.875rem',
            boxShadow: 'var(--shadow-lg)',
            pointerEvents: 'none',
            boxSizing: 'border-box',
            minWidth: `min(180px, calc(100% - ${2 * TOOLTIP_INSET}px))`,
            maxWidth: `calc(100% - ${2 * TOOLTIP_INSET}px)`,
            fontVariantNumeric: 'tabular-nums',
          }}
          data-testid="world-map-tooltip"
        >
          <div style={{
            fontSize: '0.9rem',
            fontWeight: '600',
            marginBottom: '0.5rem',
            color: 'var(--text-primary)',
            borderBottom: '1px solid var(--border-secondary)',
            paddingBottom: '0.375rem'
          }}>
            {hoveredCountry}
          </div>
          <div style={{ fontSize: '0.8rem' }}>
            <div style={{
              display: 'flex',
              justifyContent: 'space-between',
              marginBottom: '0.25rem'
            }}>
              <span style={{ color: 'var(--text-muted)' }}>{valueLabel}:</span>
              <span style={{
                fontWeight: '600',
                color: 'var(--text-primary)'
              }}>
                {(countryDataMap.get(getCountryTopologyKey(hoveredCountry))?.clicks || 0).toLocaleString()}
              </span>
            </div>
            <div style={{
              display: 'flex',
              justifyContent: 'space-between'
            }}>
              <span style={{ color: 'var(--text-muted)' }}>Percentage:</span>
              <span style={{
                fontWeight: '600',
                color: 'var(--map-4)'
              }}>
                {countryDataMap.get(getCountryTopologyKey(hoveredCountry))?.percentage || 0}%
              </span>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};

export default WorldMap;
