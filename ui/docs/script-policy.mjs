import { createHash } from 'node:crypto';
import { readFile, readdir, writeFile } from 'node:fs/promises';

const INLINE = /<script(?![^>]*\ssrc=)[^>]*>([\s\S]*?)<\/script>/g;
const CHARSET = /<meta charset="utf-8"\s*\/?>/i;

/**
 * The page with a policy that lets only our own scripts run, because readers
 * enter API keys here: files of this site, and the inline scripts the page was
 * built with, by their hashes. The search needs WebAssembly. The policy only
 * counts for what follows it, so it comes first.
 */
export function withPolicy(html) {
  const hashes = [...html.matchAll(INLINE)].map(
    ([, code]) => `'sha256-${createHash('sha256').update(code).digest('base64')}'`,
  );
  const scripts = ["'self'", "'wasm-unsafe-eval'", ...new Set(hashes)].join(' ');
  const policy = `script-src ${scripts}; object-src 'none'; base-uri 'self'`;
  if (!CHARSET.test(html)) throw new Error('A page has no place for its script policy');
  return html.replace(CHARSET, (charset) => `${charset}<meta http-equiv="Content-Security-Policy" content="${policy}">`);
}

/** Adds the policy to every page of a finished build. */
export default function scriptPolicy() {
  return {
    name: 'script-policy',
    hooks: {
      'astro:build:done': async ({ dir }) => {
        const pages = (await readdir(dir, { recursive: true })).filter((name) => name.endsWith('.html'));
        await Promise.all(pages.map(async (name) => {
          const page = new URL(name, dir);
          await writeFile(page, withPolicy(await readFile(page, 'utf8')));
        }));
      },
    },
  };
}
