/**
 * The policy pages: Markdown in `legal/` turned into pages that need no script.
 * How to publish one is in the README.
 */
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { marked } from 'marked';

export interface LegalPage {
  /** The source, for messages: `terms.md`, `terms/2027-01-15.md`. */
  file: string;
  /** The address: `/terms/`. */
  path: string;
  title: string;
  /** Short name for links. */
  label: string;
  /** The date from which it applies. */
  version: string;
  /** When a correction was made that didn't change the version. */
  updated?: string;
  published: boolean;
  /** An earlier version, replaced by the one at `/terms/`. */
  replaced: boolean;
  markdown: string;
}

export interface Company {
  template?: boolean;
  [field: string]: unknown;
}

/** The order in links. */
const NAMES = ['terms', 'privacy', 'cookies', 'dpa'];
const DATE = /^\d{4}-\d{2}-\d{2}$/;
const PLACEHOLDER = /\[TODO[^\]]*\]?/;

const read = (dir: string, file: string, path: string, replaced: boolean): LegalPage => {
  const match = /^---\n([\s\S]*?)\n---\n([\s\S]*)$/.exec(readFileSync(join(dir, file), 'utf8'));
  if (!match) throw new Error(`legal/${file} has no front matter`);
  const fields = Object.fromEntries(
    match[1].split('\n').filter(Boolean).map((line) => {
      const colon = line.indexOf(':');
      return [line.slice(0, colon).trim(), line.slice(colon + 1).trim()];
    })
  );
  if (!fields.title) throw new Error(`legal/${file} has no title`);
  return {
    file,
    path,
    title: fields.title,
    label: fields.label || fields.title,
    version: fields.version ?? '',
    updated: fields.updated || undefined,
    published: fields.published === 'true',
    replaced,
    markdown: match[2],
  };
};

/** Every page, drafts too: the current ones, then earlier Terms, the newest first. */
export const loadPages = (dir: string): LegalPage[] => {
  const current = NAMES.filter((name) => existsSync(join(dir, `${name}.md`))).map((name) =>
    read(dir, `${name}.md`, `/${name}/`, false)
  );
  const earlier = existsSync(join(dir, 'terms')) ? readdirSync(join(dir, 'terms')).sort().reverse() : [];
  return [
    ...current,
    ...earlier.map((name) => {
      const version = name.replace(/\.md$/, '');
      return read(dir, `terms/${name}`, `/terms/${version}/`, true);
    }),
  ];
};

export const loadCompany = (dir: string): Company => JSON.parse(readFileSync(join(dir, 'company.json'), 'utf8'));

/** Puts the company's details in place of `{{company.name}}` and the like. */
export const fillIn = (page: LegalPage, company: Company): string =>
  page.markdown.replace(/\{\{\s*([^}]*?)\s*\}\}/g, (_, field: string) => {
    const value = field.startsWith('company.') ? company[field.slice('company.'.length)] : undefined;
    if (typeof value !== 'string' || !value) throw new Error(`legal/${page.file} asks for ${field}, which company.json doesn't have`);
    return value;
  });

/** Throws if a page is marked as published but isn't ready for it. */
export const checkPublished = (pages: LegalPage[], company: Company): void => {
  for (const page of pages.filter((p) => p.published)) {
    const problem = (text: string) => new Error(`legal/${page.file} can't be published: ${text}`);
    if (page.replaced) {
      // It has to stay as users saw it, whatever the company is called later.
      if (page.markdown.includes('{{')) throw problem('an earlier version must have the company details written out');
      if (page.path !== `/terms/${page.version}/`) throw problem('its version must be its file name');
    } else if (company.template) {
      throw problem('the company details in legal/company.json are still a template');
    }
    if (!DATE.test(page.version)) throw problem('its version must be a date, like 2027-01-15');
    if (page.updated && !DATE.test(page.updated)) throw problem('"updated" must be a date, like 2027-01-15');
    const placeholder = PLACEHOLDER.exec(fillIn(page, company));
    if (placeholder) throw problem(`it still contains ${placeholder[0]}`);
  }
};

const escape = (text: string) => text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/"/g, '&quot;');

const longDate = (date: string) =>
  new Date(`${date}T00:00:00Z`).toLocaleDateString('en-GB', { day: 'numeric', month: 'long', year: 'numeric', timeZone: 'UTC' });

// Geometry from ui/brand/shortas-icon.svg: change both together.
const MARK = `<svg width="28" height="28" viewBox="0 0 32 32" aria-hidden="true" focusable="false"><rect width="32" height="32" rx="7" fill="#0f172a"/><path d="M18.5 13.2c-.8-1.2-2.1-1.8-3.6-1.8-2 0-3.5 1-3.5 2.6 0 3.6 7.3 2 7.3 5.9 0 1.7-1.6 2.8-3.8 2.8-1.7 0-3.1-.7-3.8-1.9" fill="none" stroke="#ffffff" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"/><circle cx="23" cy="21.5" r="2.6" fill="#f59e0b"/></svg>`;

const layout = (title: string, main: string, links: LegalPage[], indexed: boolean): string => `<!DOCTYPE html>
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    ${indexed ? '' : '<meta name="robots" content="noindex" />'}
    <title>${escape(title)} - Shortas</title>
    <link rel="icon" type="image/svg+xml" href="/favicon.svg" />
    <link rel="icon" href="/favicon.ico" sizes="32x32" />
    <link rel="stylesheet" href="/pages/pages.css" />
  </head>
  <body>
    <header class="site"><a class="brand" href="/" aria-label="Shortas home">${MARK}<span aria-hidden="true">shortas<span class="dot">.</span></span></a></header>
    <main>
${main}
    </main>
    <footer class="site">
      <nav aria-label="Policies"><a href="/">Home</a>${links.map((p) => `<a href="${p.path}">${escape(p.label)}</a>`).join('')}</nav>
    </footer>
  </body>
</html>
`;

/** The page's HTML. `all` gives the links to the other pages and versions. */
export const renderPage = (page: LegalPage, all: LegalPage[], company: Company): string => {
  const shown = all.filter((p) => p.published || !page.published);
  const current = shown.filter((p) => !p.replaced);
  const earlier = page.path === '/terms/' ? shown.filter((p) => p.replaced) : [];
  const body = (marked.parse(fillIn(page, company), { async: false }) as string)
    // Wide tables scroll by themselves, also with the keyboard.
    .replace(/<table>/g, '<div class="table" role="region" aria-label="Table" tabindex="0"><table>')
    .replace(/<\/table>/g, '</table></div>')
    .replace(/\[TODO[^\]]*\]/g, '<mark>$&</mark>');
  const notes = [
    page.published ? '' : '<p class="note"><strong>Draft.</strong> This text has not been published and does not apply.</p>',
    page.replaced ? '<p class="note"><strong>Replaced.</strong> This is an earlier version. <a href="/terms/">Read the current one</a>.</p>' : '',
  ].join('');
  // A draft has no date yet.
  const dates = !DATE.test(page.version) ? '' : `<p class="version">Version ${escape(page.version)}. Applies from ${longDate(page.version)}.${page.updated ? ` Corrected on ${longDate(page.updated)}.` : ''}</p>`;
  const versions = earlier.length
    ? `<h2>Earlier versions</h2><ul>${earlier.map((p) => `<li><a href="${p.path}">${escape(p.version)}</a></li>`).join('')}</ul>`
    : '';
  return layout(page.title, `${notes}<h1>${escape(page.title)}</h1>${dates}${body}${versions}`, current, page.published && !page.replaced);
};

export const renderNotFound = (pages: LegalPage[]): string =>
  layout(
    'Page not found',
    '<h1>Page not found</h1><p>There is no page at this address.</p><p><a href="/">Go to the home page</a></p>',
    pages.filter((p) => p.published && !p.replaced),
    false
  );
