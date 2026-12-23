/** Threat types from Safe Browsing, as the customer dashboard words them (`routeHelpers.ts`). */
const THREATS: Record<string, string> = {
  MALWARE: 'malware',
  SOCIAL_ENGINEERING: 'phishing',
  UNWANTED_SOFTWARE: 'unwanted software',
  POTENTIALLY_HARMFUL_APPLICATION: 'harmful app',
};

/** A threat type in words; one the panel doesn't know is shown as it was reported. */
export const threatName = (type: string): string => THREATS[type] ?? type;
