import { readFileSync } from 'fs';
import { join } from 'path';

// jsdom doesn't lay out CSS, so check the rules that keep rows from
// leaving half of themselves, or all of themselves, empty.
const css = readFileSync(join(__dirname, 'DesignSystem.css'), 'utf8').replace(/\s+/g, ' ');

it('lets a lone card of a two-card row take the whole row', () => {
  expect(css).toContain('.section-row.two-cols > :only-child { grid-column: 1 / -1; }');
});

it('lets a row without cards take no space', () => {
  expect(css).toContain('.section-row:empty { display: none; }');
});
