import { getDocsUrl } from './runtimeEnv';

/** Pages of the customer guide (`ui/docs`) that the landing page links to. */
export const GUIDE_PAGES = {
  start: { path: '/', published: true },
  conversionTracking: { path: '/conversion-tracking/', published: true },
  // Still a draft. A test compares this with the page itself.
  aiAssistants: { path: '/ai-assistants/', published: false },
  api: { path: '/api/', published: true },
};

/** The address of a page of the guide, or nothing when there is no such page to open. */
export const getGuideLink = (page: keyof typeof GUIDE_PAGES): string | undefined => {
  const docsUrl = getDocsUrl();
  const { path, published } = GUIDE_PAGES[page];
  return docsUrl && published ? `${docsUrl}${path}` : undefined;
};

/** Attributes for links that leave the landing page. */
export const EXTERNAL = { target: '_blank', rel: 'noopener noreferrer' } as const;
