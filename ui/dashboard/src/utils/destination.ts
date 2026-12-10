/**
 * What is wrong with a destination, if anything. It needs a scheme: without
 * one it doesn't lead where the user means, and the API refuses it.
 */
export const destinationError = (dest?: string): string | undefined => {
  if (!dest?.trim()) return 'Destination URL is required';
  try {
    new URL(dest);
    return undefined;
  } catch {
    return 'Use a full address, such as https://example.com';
  }
};
