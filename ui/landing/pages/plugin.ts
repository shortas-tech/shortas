import { join, resolve } from 'node:path';
import type { Plugin } from 'vite';
import { checkPublished, loadCompany, loadPages, renderNotFound, renderPage } from './legal.ts';

const LINKS = 'virtual:legal-pages';

/**
 * Adds the published policy pages and 404.html to the build. `npm start` also
 * shows drafts, and with `drafts` the build has them too, marked as such: only
 * for the local stack. The app gets links to the pages of the build from
 * `virtual:legal-pages`.
 */
export const legalPages = (root: string, drafts = false): Plugin => {
  const dir = join(root, 'legal');
  const pages = loadPages(dir);
  const company = loadCompany(dir);
  const built = pages.filter((page) => page.published || drafts);
  const files = new Map<string, () => string>([
    [resolve(root, '404.html'), () => renderNotFound(pages)],
    ...built.map((page): [string, () => string] => [
      resolve(root, `.${page.path}index.html`),
      () => renderPage(page, pages, company),
    ]),
  ]);

  return {
    name: 'legal-pages',
    enforce: 'pre',
    config(_, { command }) {
      if (command !== 'build') return;
      checkPublished(pages, company);
      return { build: { rollupOptions: { input: [resolve(root, 'index.html'), ...files.keys()] } } };
    },
    resolveId(id) {
      if (id === LINKS) return `\0${LINKS}`;
      if (files.has(id)) return id;
    },
    load(id) {
      if (id === `\0${LINKS}`) {
        const links = built.filter((page) => !page.replaced).map(({ path, label }) => ({ path, label }));
        return `export default ${JSON.stringify(links)};`;
      }
      return files.get(id)?.();
    },
    configureServer(server) {
      server.watcher.add(dir);
      server.middlewares.use(async (request, response, next) => {
        try {
          const path = (request.url ?? '').split('?')[0].replace(/\/?$/, '/');
          // Read again, so a change shows after a reload.
          const now = loadPages(dir);
          const page = now.find((p) => p.path === path);
          if (!page) return next();
          response.setHeader('Content-Type', 'text/html');
          response.end(await server.transformIndexHtml(path, renderPage(page, now, loadCompany(dir))));
        } catch (error) {
          next(error);
        }
      });
    },
  };
};
