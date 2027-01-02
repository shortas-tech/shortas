import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const read = (path: string) => readFileSync(join(process.cwd(), path), 'utf8');
const admin = read('src/index.css');
const dashboard = read('../dashboard/src/components/DesignSystem.css');

/** The light theme's custom properties; names with --theme- belong to the dashboard's themes. */
function light(css: string): Record<string, string> {
  const found: Record<string, string> = {};
  for (const [, body] of css.replace(/\/\*[\s\S]*?\*\//g, '').matchAll(/(?:^|\n):root \{([^}]*)\}/g)) {
    for (const [, name, value] of body.matchAll(/(--[\w-]+):\s*([^;]+);/g)) found[name.replace('--theme-', '--')] ??= value.trim();
  }
  return found;
}

const rule = (selector: string) => admin.slice(admin.indexOf(`${selector} {`)).match(/\{([^}]*)\}/)![1];

it.each([
  '--bg-primary', '--bg-secondary', '--bg-tertiary', '--text-primary', '--text-secondary', '--text-muted',
  '--border-primary', '--border-secondary', '--rule-ink', '--ink-accent', '--ink-error', '--figure-count',
  '--bar-fill', '--bar-track', '--fill-primary', '--fill-primary-hover', '--fill-error', '--fill-error-hover',
])('%s is the same as in the dashboard', (name) => {
  expect(light(admin)[name]).toMatch(/^#/);
  expect(light(admin)[name]).toBe(light(dashboard)[name]);
});

it('an active route has the text colour and a blocked one is red', () => {
  expect(rule('.status-label.good')).toContain('color: var(--text-primary)');
  expect(rule('.status-label.bad')).toContain('color: var(--ink-error)');
});
