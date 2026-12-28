/**
 * Checks for a route's link preview: what apps such as Slack or WhatsApp show
 * when the link is shared. They match the API's, which refuses the same values.
 */

export const PREVIEW_TITLE_MAX = 200;
export const PREVIEW_DESCRIPTION_MAX = 500;
export const PREVIEW_IMAGE_URL_MAX = 2048;

export interface LinkPreview {
  opengraph?: boolean;
  og_title?: string;
  og_description?: string;
  og_image_url?: string;
}

export type LinkPreviewField = 'og_title' | 'og_description' | 'og_image_url';

/** Length in characters, as the API counts them, not UTF-16 units. */
const length = (value: string) => Array.from(value).length;

export const previewTitleError = (preview: LinkPreview): string | undefined => {
  const title = preview.og_title?.trim() ?? '';
  if (!title) return 'A preview title is required while OpenGraph is on';
  if (length(title) > PREVIEW_TITLE_MAX) return `Use at most ${PREVIEW_TITLE_MAX} characters`;
  return undefined;
};

export const previewDescriptionError = (preview: LinkPreview): string | undefined => {
  const description = preview.og_description?.trim() ?? '';
  if (length(description) > PREVIEW_DESCRIPTION_MAX) return `Use at most ${PREVIEW_DESCRIPTION_MAX} characters`;
  return undefined;
};

export const previewImageUrlError = (preview: LinkPreview): string | undefined => {
  const image = preview.og_image_url?.trim() ?? '';
  if (!image) return undefined;
  let url: URL;
  try {
    url = new URL(image);
  } catch {
    return 'Use a full https address, such as https://example.com/card.png';
  }
  if (url.protocol !== 'https:' || !url.hostname) {
    return 'Use a full https address, such as https://example.com/card.png';
  }
  if (image.length > PREVIEW_IMAGE_URL_MAX) return `Use at most ${PREVIEW_IMAGE_URL_MAX} characters`;
  return undefined;
};

/** Every problem with the preview, by field. None while OpenGraph is off. */
export const linkPreviewErrors = (preview: LinkPreview): Partial<Record<LinkPreviewField, string>> => {
  if (!preview.opengraph) return {};
  const errors: Partial<Record<LinkPreviewField, string>> = {};
  const title = previewTitleError(preview);
  const description = previewDescriptionError(preview);
  const image = previewImageUrlError(preview);
  if (title) errors.og_title = title;
  if (description) errors.og_description = description;
  if (image) errors.og_image_url = image;
  return errors;
};
