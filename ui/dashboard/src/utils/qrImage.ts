import { getRouteImagesBaseUrl } from '../config/runtimeEnv';

/** An object URL for an image, once it is known that the browser can draw it. */
export const toImageUrl = (blob: Blob): Promise<string> =>
  new Promise((resolve, reject) => {
    const url = URL.createObjectURL(blob);
    const image = new Image();
    image.onload = () => resolve(url);
    image.onerror = () => {
      URL.revokeObjectURL(url);
      reject(new Error('The image cannot be read'));
    };
    image.src = url;
  });

/**
 * Fetches a stored image as an object URL. It skips the browser's cache, which
 * can hold an older image, or a copy without the headers that let us read it.
 */
export const fetchImageUrl = async (url: string): Promise<string> => {
  const response = await fetch(url, { cache: 'reload' });
  if (!response.ok) throw new Error(`The image could not be loaded (${response.status})`);
  return toImageUrl(await response.blob());
};

/** The logo types the API signs uploads for, by content type. */
export const LOGO_EXTENSIONS: Record<string, string> = {
  'image/png': 'png',
  'image/jpeg': 'jpg',
  'image/gif': 'gif',
  'image/webp': 'webp',
  'image/svg+xml': 'svg',
};

/**
 * Where a file uploaded to a presigned URL can be read: the same address
 * without the signature, or on AWS, where uploads go to S3 but only CloudFront
 * may read it, the same path at the images address. A new file can replace one
 * at the same address, so it gets a version, which caches keep apart.
 */
export const publicUrl = (uploadUrl: string): string => {
  let url = new URL(uploadUrl);
  const images = getRouteImagesBaseUrl();
  if (images && new URL(images).origin !== url.origin) url = new URL(`/route-images${url.pathname}`, images);
  url.search = `?v=${Date.now()}`;
  return url.toString();
};

/** Uploads a file to a presigned URL, and fails when the storage refuses it. */
export const uploadFile = async (url: string, body: Blob, contentType: string): Promise<void> => {
  const response = await fetch(url, { method: 'PUT', body, headers: { 'Content-Type': contentType } });
  if (!response.ok) throw new Error(`The upload was refused (${response.status})`);
};

/** The same SVG drawing with another width and height. Its viewBox scales it. */
export const resizeSvg = async (svg: Blob, size: number): Promise<Blob> => {
  const root = new DOMParser().parseFromString(await svg.text(), 'image/svg+xml').documentElement;
  root.setAttribute('width', String(size));
  root.setAttribute('height', String(size));
  const text = new XMLSerializer().serializeToString(root);
  return new Blob([`<?xml version="1.0" standalone="no"?>\n${text}`], { type: 'image/svg+xml' });
};
