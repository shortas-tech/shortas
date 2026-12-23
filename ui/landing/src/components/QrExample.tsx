import React, { useState } from 'react';

type DotStyle = 'square' | 'rounded' | 'dots';

const DOT_STYLES: DotStyle[] = ['square', 'rounded', 'dots'];

const QR_COLORS = [
  { hex: '#0f172a', label: 'Ink navy' },
  { hex: '#2563eb', label: 'Cobalt blue' },
  { hex: '#059669', label: 'Emerald' },
  { hex: '#7c3aed', label: 'Violet' },
];

const QR_MATRIX: number[][] = [
  [1, 1, 1, 1, 1, 0, 1, 0, 1, 1, 1, 1, 1],
  [1, 0, 0, 0, 1, 0, 0, 1, 1, 0, 0, 0, 1],
  [1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1],
  [1, 0, 0, 0, 1, 0, 1, 1, 1, 0, 0, 0, 1],
  [1, 1, 1, 1, 1, 0, 0, 1, 1, 1, 1, 1, 1],
  [0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0],
  [1, 0, 1, 1, 0, 1, 0, 1, 1, 0, 1, 0, 1],
  [0, 1, 0, 0, 1, 0, 1, 0, 0, 1, 0, 1, 0],
  [1, 1, 1, 1, 1, 0, 1, 1, 0, 1, 1, 0, 1],
  [1, 0, 0, 0, 1, 0, 0, 1, 1, 0, 0, 1, 0],
  [1, 0, 1, 0, 1, 0, 1, 0, 1, 1, 0, 1, 1],
  [1, 0, 0, 0, 1, 0, 1, 1, 0, 0, 1, 0, 1],
  [1, 1, 1, 1, 1, 0, 0, 1, 1, 0, 1, 1, 1],
];

const QrExample: React.FC = () => {
  const [dotStyle, setDotStyle] = useState<DotStyle>('rounded');
  const [color, setColor] = useState<string>(QR_COLORS[1].hex);
  const [hasLogo, setHasLogo] = useState<boolean>(true);

  const isCenterLogoCell = (row: number, col: number) =>
    hasLogo && row >= 5 && row <= 7 && col >= 5 && col <= 7;

  return (
    <figure className="feature-example qr" aria-label="QR code designer example">
      <div className="qr-controls">
        <div className="feature-example-head">
          <div className="options" role="group" aria-label="QR dot style">
            {DOT_STYLES.map((style) => (
              <button
                key={style}
                type="button"
                className={`option${dotStyle === style ? ' is-active' : ''}`}
                aria-pressed={dotStyle === style}
                onClick={() => setDotStyle(style)}
              >
                {style.charAt(0).toUpperCase() + style.slice(1)}
              </button>
            ))}
          </div>
          <span className="example-label">Example</span>
        </div>

        <div className="qr-options">
          <div className="qr-swatches" role="group" aria-label="QR foreground color">
            {QR_COLORS.map((swatch) => (
              <button
                key={swatch.hex}
                type="button"
                className={`qr-swatch${color === swatch.hex ? ' is-active' : ''}`}
                style={{ backgroundColor: swatch.hex }}
                aria-label={swatch.label}
                aria-pressed={color === swatch.hex}
                onClick={() => setColor(swatch.hex)}
              />
            ))}
          </div>
          <button
            type="button"
            className={`option${hasLogo ? ' is-active' : ''}`}
            aria-pressed={hasLogo}
            onClick={() => setHasLogo((v) => !v)}
          >
            {hasLogo ? 'Center logo: On' : 'Center logo: Off'}
          </button>
          <span className="qr-format">ECC {hasLogo ? 'H' : 'M'} · SVG</span>
        </div>
      </div>

      <div className="qr-preview" role="img" aria-label={`QR preview in ${dotStyle} style`}>
        <svg viewBox="0 0 130 130" aria-hidden="true">
          <rect width="130" height="130" rx="8" fill="#ffffff" />
          {QR_MATRIX.map((row, r) =>
            row.map((val, c) => {
              if (!val || isCenterLogoCell(r, c)) return null;
              const x = c * 10 + 1;
              const y = r * 10 + 1;
              if (dotStyle === 'dots') {
                return (
                  <circle
                    key={`${r}-${c}`}
                    cx={x + 4}
                    cy={y + 4}
                    r={3.8}
                    fill={color}
                  />
                );
              }
              return (
                <rect
                  key={`${r}-${c}`}
                  x={x}
                  y={y}
                  width={8}
                  height={8}
                  rx={dotStyle === 'rounded' ? 2.6 : 0.4}
                  fill={color}
                />
              );
            })
          )}
          {hasLogo && (
            <g>
              <rect x="49" y="49" width="32" height="32" rx="7" fill="#0f172a" />
              <path
                d="M68.5 62.2c-.8-1.2-2.1-1.8-3.6-1.8-2 0-3.5 1-3.5 2.6 0 3.6 7.3 2 7.3 5.9 0 1.7-1.6 2.8-3.8 2.8-1.7 0-3.1-.7-3.8-1.9"
                fill="none"
                stroke="#ffffff"
                strokeWidth="3"
                strokeLinecap="round"
                strokeLinejoin="round"
              />
              <circle cx="73" cy="70.5" r="2.6" fill="#f59e0b" />
            </g>
          )}
        </svg>
      </div>
    </figure>
  );
};

export default QrExample;
