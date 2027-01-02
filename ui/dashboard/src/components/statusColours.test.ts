import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const css = readFileSync(join(process.cwd(), 'src/components/DesignSystem.css'), 'utf8');
const rule = (selector: string) => css.slice(css.indexOf(`${selector} {`)).match(/\{([^}]*)\}/)![1];

it.each([
  ['a rise', '.change.up'],
  ['a good status', '.status-label.good'],
  ['an active route', '.badge-success'],
])('%s has the text colour', (_what, selector) => expect(rule(selector)).toContain('color: var(--text-primary)'));

it.each([
  ['a fall', '.change.down'],
  ['a bad status', '.status-label.bad'],
  ['a blocked route', '.badge-error'],
])('%s is red', (_what, selector) => expect(rule(selector)).toContain('color: var(--ink-error)'));

it('a pending status has a dashed outline and the text colour', () => {
  expect(rule('.status-label.wait')).toContain('border-style: dashed');
  expect(rule('.status-label.wait')).toContain('color: var(--text-primary)');
});
