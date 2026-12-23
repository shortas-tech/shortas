import { readFileSync } from 'fs';
import { join } from 'path';

// jsdom doesn't lay out CSS, so check the rules that keep rows from
// leaving half of themselves, or all of themselves, empty.
const css = readFileSync(join(__dirname, 'DesignSystem.css'), 'utf8').replace(/\s+/g, ' ');

it('lets a lone section of a pair take the whole row', () => {
  expect(css).toContain('.ledger-pair > :only-child { grid-column: 1 / -1; }');
});

it('lets an empty pair take no space', () => {
  expect(css).toContain('.ledger-pair:empty { display: none; }');
});
