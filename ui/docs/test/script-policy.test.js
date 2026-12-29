import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, readdirSync } from 'node:fs';
import { test } from 'node:test';
import { withPolicy } from '../script-policy.mjs';

const dist = new URL('../dist/', import.meta.url);
const pages = readdirSync(dist, { recursive: true }).filter((p) => p.endsWith('.html'));

test('every page allows its own scripts and no others', () => {
  assert.ok(pages.length > 10);
  for (const page of pages) {
    const html = readFileSync(new URL(page, dist), 'utf8');
    const policies = [...html.matchAll(/<meta http-equiv="Content-Security-Policy" content="([^"]*)">/g)];
    assert.equal(policies.length, 1, page);
    const [{ 1: policy, index }] = policies;
    assert.ok(index < html.indexOf('<script'), `${page}: a script comes before the policy`);
    assert.doesNotMatch(policy, /unsafe-inline|'unsafe-eval'|https?:|\*/, page);
    for (const [tag, attributes, code] of html.matchAll(/<script([^>]*)>([\s\S]*?)<\/script>/g)) {
      const source = attributes.match(/\ssrc="([^"]*)"/)?.[1];
      if (source) assert.match(source, /^\/[^/]/, `${page}: ${tag}`);
      else assert.ok(policy.includes(createHash('sha256').update(code).digest('base64')), `${page}: ${tag.slice(0, 80)}`);
    }
    // Handlers in attributes would be blocked.
    assert.doesNotMatch(html.replace(/<script[\s\S]*?<\/script>|data-code="[^"]*"/g, ''), /<[^>]+\son\w+=/, page);
  }
});

test('a page without a place for the policy fails the build', () => {
  assert.throws(() => withPolicy('<html><script>1</script></html>'));
});
