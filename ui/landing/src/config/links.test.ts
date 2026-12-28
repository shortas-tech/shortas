import { existsSync, readFileSync } from 'fs';
import { join } from 'path';
import { getGuideLink, GUIDE_PAGES } from './links';

describe('getGuideLink', () => {
  const originalEnv = process.env.REACT_APP_DOCS_URL;

  beforeEach(() => {
    delete process.env.REACT_APP_DOCS_URL;
  });

  afterEach(() => {
    delete window.__APP_ENV__;
    if (originalEnv === undefined) delete process.env.REACT_APP_DOCS_URL;
    else process.env.REACT_APP_DOCS_URL = originalEnv;
  });

  it.each(['https://docs.example.com', 'https://docs.example.com/'])('leads to the guide at %s', (url) => {
    window.__APP_ENV__ = { REACT_APP_DOCS_URL: url };
    expect(getGuideLink('start')).toBe('https://docs.example.com/');
    expect(getGuideLink('conversionTracking')).toBe('https://docs.example.com/conversion-tracking/');
    expect(getGuideLink('api')).toBe('https://docs.example.com/api/');
  });

  it('gives no link without a configured guide', () => {
    expect(getGuideLink('start')).toBeUndefined();
    window.__APP_ENV__ = { REACT_APP_DOCS_URL: '' };
    expect(getGuideLink('start')).toBeUndefined();
  });

  it.each(Object.entries(GUIDE_PAGES))('knows whether the guide has the page %s', (_, { path, published }) => {
    const name = path.replace(/\//g, '') || 'index';
    // A section's first page is the index of its folder.
    const file = [`${name}.md`, `${name}/index.md`]
      .map((candidate) => join(__dirname, '../../../docs/src/content/docs', candidate))
      .find(existsSync);
    expect(file).toBeDefined();
    expect(!/^draft: true$/m.test(readFileSync(file!, 'utf8'))).toBe(published);
  });
});
