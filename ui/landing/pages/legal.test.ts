// @vitest-environment node
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { legalPages } from './plugin.ts';
import { checkPublished, Company, loadCompany, loadPages, renderNotFound, renderPage } from './legal.ts';

const company: Company = { name: 'Example <GmbH>', privacyEmail: 'privacy@example.com' };
let dir: string;

const write = (file: string, body: string, fields: Record<string, string | boolean> = {}) => {
  const all = { title: 'Terms of service', label: 'Terms', version: '2027-01-15', published: true, ...fields };
  const head = Object.entries(all).map(([key, value]) => `${key}: ${value}`).join('\n');
  mkdirSync(dirname(join(dir, file)), { recursive: true });
  writeFileSync(join(dir, file), `---\n${head}\n---\n${body}\n`);
};
const render = (path: string) => {
  const pages = loadPages(dir);
  return renderPage(pages.find((p) => p.path === path)!, pages, company);
};
const check = (c: Company = company) => () => checkPublished(loadPages(dir), c);

beforeEach(() => { dir = mkdtempSync(join(tmpdir(), 'legal-')); });
afterEach(() => rmSync(dir, { recursive: true }));

describe('a published page', () => {
  it('shows its text, version and date without a script', () => {
    write('terms.md', '## Contact\n\nWrite to {{company.privacyEmail}}.', { updated: '2027-02-01' });
    expect(check()).not.toThrow();
    const html = render('/terms/');
    expect(html).toContain('<h1>Terms of service</h1>');
    expect(html).toContain('Version 2027-01-15. Applies from 15 January 2027. Corrected on 1 February 2027.');
    expect(html).toContain('<a href="mailto:privacy@example.com">');
    expect(html).not.toContain('<script');
    expect(html).not.toContain('Draft.');
    expect(html).not.toContain('noindex');
  });

  it('lets a wide table scroll by itself', () => {
    write('terms.md', '| a | b |\n|---|---|\n| 1 | 2 |');
    expect(render('/terms/')).toMatch(/<div class="table"[^>]*tabindex="0"><table>[\s\S]*<\/table><\/div>/);
  });

  it('links to other published pages, not to drafts', () => {
    write('terms.md', 'x');
    write('privacy.md', 'x', { label: 'Privacy' });
    write('cookies.md', 'x', { label: 'Cookies', published: false });
    const html = render('/terms/');
    expect(html).toContain('<a href="/privacy/">Privacy</a>');
    expect(html).not.toContain('/cookies/');
  });
});

describe('what can not be published', () => {
  it.each([
    ['a placeholder', 'Address: [TODO: address]', {}, company, /terms\.md.*\[TODO: address\]/],
    ['a company that is a template', 'x', {}, { ...company, template: true }, /company details.*template/],
    ['a version that is not a date', 'x', { version: 'draft' }, company, /version must be a date/],
    ['a field the company does not have', '{{company.vat}}', {}, company, /company\.vat/],
  ])('%s', (_, body, fields, details, message) => {
    write('terms.md', body, fields);
    expect(check(details)).toThrow(message);
  });

  it('a placeholder that comes from the company details', () => {
    write('terms.md', '{{company.name}}');
    expect(check({ name: '[TODO: name]' })).toThrow(/\[TODO: name\]/);
  });
});

it('a draft may have placeholders, and says that it is one', () => {
  write('terms.md', 'Address: [TODO: address]', { published: false });
  expect(check({ template: true })).not.toThrow();
  expect(render('/terms/')).toContain('<strong>Draft.</strong>');
  expect(render('/terms/')).toContain('<mark>[TODO: address]</mark>');
});

describe('an earlier version of the Terms', () => {
  it('stays readable, marked as replaced, and is linked from the current one', () => {
    write('terms.md', 'new', { version: '2027-06-01' });
    write('terms/2027-01-15.md', 'old text');
    write('terms/2027-03-01.md', 'newer', { version: '2027-03-01' });
    expect(check()).not.toThrow();
    const old = render('/terms/2027-01-15/');
    expect(old).toContain('old text');
    expect(old).toContain('<strong>Replaced.</strong>');
    expect(old).toContain('<a href="/terms/">');
    expect(render('/terms/').indexOf('/terms/2027-03-01/')).toBeLessThan(render('/terms/').indexOf('/terms/2027-01-15/'));
    expect(render('/terms/')).toContain('Earlier versions');
  });

  it('does not change with the company details', () => {
    write('terms/2027-01-15.md', '{{company.name}}');
    expect(check()).toThrow(/written out/);
  });

  it('has its version as its file name', () => {
    write('terms/2027-01-15.md', 'x', { version: '2027-01-16' });
    expect(check()).toThrow(/file name/);
  });
});

it('the page for unknown addresses leads home', () => {
  write('terms.md', 'x', { published: false });
  const html = renderNotFound(loadPages(dir));
  expect(html).toContain('<a href="/">Go to the home page</a>');
  expect(html).not.toContain('/terms/');
});

describe('the policies in legal/', () => {
  const real = join(import.meta.dirname, '../legal');

  it('are all there and can be built as they are', () => {
    const pages = loadPages(real);
    expect(pages.filter((p) => !p.replaced).map((p) => p.path)).toEqual(['/terms/', '/privacy/', '/cookies/', '/dpa/']);
    expect(() => checkPublished(pages, loadCompany(real))).not.toThrow();
    pages.forEach((page) => expect(renderPage(page, pages, loadCompany(real))).toContain('<h1>'));
  });

  it('can not be published while the company is a template', () => {
    const pages = loadPages(real).map((page) => ({ ...page, published: true }));
    expect(() => checkPublished(pages, { ...loadCompany(real), template: true })).toThrow(/template/);
  });
});

it('the build has drafts only when asked to', () => {
  write('legal/terms.md', 'x', { published: false });
  write('legal/privacy.md', 'x', { label: 'Privacy' });
  writeFileSync(join(dir, 'legal/company.json'), JSON.stringify(company));
  const load = (id: string, drafts?: boolean) => (legalPages(dir, drafts).load as (id: string) => string | undefined)(id);
  const terms = join(dir, 'terms/index.html');
  expect(load(terms)).toBeUndefined();
  expect(load('\0virtual:legal-pages')).not.toContain('/terms/');
  expect(load(terms, true)).toContain('<strong>Draft.</strong>');
  expect(load('\0virtual:legal-pages', true)).toContain('/terms/');
  expect(load('\0virtual:legal-pages', true)).toContain('/privacy/');
});
