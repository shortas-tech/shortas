import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const css = readFileSync(join(process.cwd(), 'src/components/DesignSystem.css'), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');

/** The custom properties a theme ends up with; later blocks win. */
function properties(dark: boolean): Record<string, string> {
  const found: Record<string, string> = {};
  for (const [, selector, body] of css.matchAll(/(:root|\[data-theme="dark"\]) \{([^}]*)\}/g)) {
    if (selector !== ':root' && !dark) continue;
    for (const [, name, value] of body.matchAll(/(--[\w-]+):\s*([^;]+);/g)) found[name] = value.trim();
  }
  return found;
}

function colour(theme: Record<string, string>, name: string): string {
  const value = theme[name];
  const reference = value?.match(/^var\((--[\w-]+)\)$/);
  return reference ? colour(theme, reference[1]) : value;
}

function luminance(hex: string): number {
  const [r, g, b] = [1, 3, 5]
    .map((i) => parseInt(hex.slice(i, i + 2), 16) / 255)
    .map((c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

const contrast = (a: string, b: string): number => {
  const [light, dark] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (light + 0.05) / (dark + 0.05);
};

const SURFACES = ['--bg-primary', '--bg-secondary', '--bg-tertiary', '--bg-elevated'];
const TEXT = [
  '--text-primary', '--text-secondary', '--text-muted', '--ink-accent', '--ink-error',
  '--figure-clicks', '--figure-revenue-text', '--figure-count',
];

describe.each([['light', false], ['dark', true]])('%s theme', (_name, dark) => {
  const theme = properties(dark);
  const between = (a: string, b: string) => contrast(colour(theme, a), colour(theme, b));

  it.each(TEXT.flatMap((text) => SURFACES.map((surface) => [text, surface])))(
    '%s can be read on %s',
    (text, surface) => expect(between(text, surface)).toBeGreaterThanOrEqual(4.5)
  );

  it.each([
    ['--on-primary', '--fill-primary'],
    ['--on-primary', '--fill-primary-hover'],
    ['--ink-accent', '--accent-soft'],
    ['--text-primary', '--accent-soft'],
    ['--ink-error', '--error-soft'],
    ['--text-primary', '--error-soft'],
  ])('%s can be read on %s', (text, surface) => expect(between(text, surface)).toBeGreaterThanOrEqual(4.5));

  it('white can be read on the button that deletes', () => {
    expect(contrast('#ffffff', colour(theme, '--fill-error'))).toBeGreaterThanOrEqual(4.5);
    expect(contrast('#ffffff', colour(theme, '--fill-error-hover'))).toBeGreaterThanOrEqual(4.5);
  });

  it.each(['--figure-clicks', '--figure-revenue-line', '--figure-count'])('the line %s stands out', (line) =>
    expect(between(line, '--bg-secondary')).toBeGreaterThanOrEqual(3)
  );
});
