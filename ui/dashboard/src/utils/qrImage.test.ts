import { publicUrl } from './qrImage';

describe('publicUrl', () => {
  const env = window.__APP_ENV__;
  afterEach(() => { window.__APP_ENV__ = env; });

  const readAt = (images: string, uploadUrl: string) => {
    window.__APP_ENV__ = { REACT_APP_ROUTE_IMAGES_BASE_URL: images };
    return publicUrl(uploadUrl).replace(/\d+$/, 'N');
  };

  it('keeps the address when uploads and images share one', () => {
    expect(readAt('https://images.example.com', 'https://images.example.com/route-images/o/r/qr-logo.png?X-Amz-Signature=abc'))
      .toBe('https://images.example.com/route-images/o/r/qr-logo.png?v=N');
  });

  it('uses the images address when uploads go to S3', () => {
    expect(readAt('https://images.example.com', 'https://shortas-images.s3.us-east-1.amazonaws.com/o/r/qr-logo.png?X-Amz-Signature=abc'))
      .toBe('https://images.example.com/route-images/o/r/qr-logo.png?v=N');
  });
});
