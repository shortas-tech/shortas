import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const css = readFileSync(join(import.meta.dirname, 'index.css'), 'utf8');

/** A colour from index.css, or the value itself. */
const colour = (name: string) => {
  if (name.startsWith('#')) return name;
  const value = css.match(new RegExp(`${name}:\\s*(#[0-9a-f]{6});`))?.[1];
  if (!value) throw new Error(`${name} is not in index.css`);
  return value;
};

const luminance = (hex: string) => {
  const [red, green, blue] = [1, 3, 5].map((start) => {
    const part = parseInt(hex.slice(start, start + 2), 16) / 255;
    return part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
};

const contrast = (one: string, other: string) => {
  const [dark, light] = [luminance(colour(one)), luminance(colour(other))].sort((a, b) => a - b);
  return (light + 0.05) / (dark + 0.05);
};

const LIGHT = ['--color-bg', '--color-bg-secondary', '--color-bg-subtle', '--color-link-soft', '--accent-plan'];
const DARK = ['--color-dark-bg', '--color-dark-surface'];

describe('Text is readable on every background it is used on', () => {
  it.each([
    ['--color-text', [...LIGHT, '--figure-revenue', '--accent-revenue-hover']],
    ['--color-text-secondary', LIGHT],
    ['--color-text-muted', LIGHT],
    ['--color-link', LIGHT],
    ['--figure-revenue-text', [...LIGHT, '--accent-revenue-soft']],
    ['#ffffff', ['--color-text', '--figure-clicks', '--accent-clicks-hover']],
    ['--color-dark-text', DARK],
    ['--color-dark-text-secondary', DARK],
    ['--color-dark-link', DARK],
    ['--color-dark-revenue', DARK],
  ])('%s', (text, backgrounds) => {
    for (const background of backgrounds) {
      expect(contrast(text, background), `${text} on ${background}`).toBeGreaterThanOrEqual(4.5);
    }
  });
});
