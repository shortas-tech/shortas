import { defineConfig } from 'astro/config';
import starlight from '@astrojs/starlight';
import linksValidator from 'starlight-links-validator';
import scriptPolicy from './script-policy.mjs';

const page = (slug, badge) => ({ slug, ...(badge && { badge }) });

export default defineConfig({
  // Every environment runs the same build, so there is no `site`: no address
  // of one environment may end up in the pages of another.
  trailingSlash: 'always',
  integrations: [
    starlight({
      title: 'shortas',
      description: 'How to do things with Shortas.',
      logo: { src: './src/assets/shortas-icon.svg', alt: '' },
      favicon: '/favicon.svg',
      customCss: [
        '@fontsource-variable/dm-sans',
        '@fontsource-variable/bricolage-grotesque',
        '@fontsource-variable/jetbrains-mono',
        './src/styles/theme.css',
      ],
      components: { Footer: './src/components/Footer.astro' },
      head: [
        { tag: 'link', attrs: { rel: 'apple-touch-icon', href: '/apple-touch-icon.png' } },
        // Written when the site is served; see public/env.js.
        { tag: 'script', attrs: { src: '/env.js', defer: true } },
        { tag: 'script', attrs: { src: '/env-links.js', defer: true } },
        { tag: 'script', attrs: { src: '/run-examples.js', type: 'module' } },
      ],
      sidebar: [
        { slug: 'index' },
        { label: 'Links', items: [page('links'), page('domains'), page('routing-rules'), page('blocked-links')] },
        { label: 'Results', items: [page('statistics'), page('conversion-tracking', 'Pro')] },
        { label: 'Account', items: [page('workspaces'), page('plans')] },
        { label: 'Connect', items: [page('ai-assistants', 'Pro')] },
        {
          label: 'API',
          items: [
            page('api', 'Pro'),
            ...['keys', 'routes', 'statistics', 'conversions', 'workspace', 'errors'].map((name) => page(`api/${name}`)),
          ],
        },
      ],
      plugins: [linksValidator()],
    }),
    scriptPolicy(),
  ],
});
