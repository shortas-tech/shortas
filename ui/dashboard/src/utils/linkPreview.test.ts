import { linkPreviewErrors } from './linkPreview';

describe('linkPreviewErrors', () => {
  it('needs nothing while OpenGraph is off', () => {
    expect(linkPreviewErrors({ opengraph: false })).toEqual({});
  });

  it('needs a title while OpenGraph is on', () => {
    expect(linkPreviewErrors({ opengraph: true }).ogTitle).toMatch(/title is required/);
    expect(linkPreviewErrors({ opengraph: true, ogTitle: '   ' }).ogTitle).toMatch(/title is required/);
    expect(linkPreviewErrors({ opengraph: true, ogTitle: 'Spring sale' })).toEqual({});
  });

  it('limits title and description length in characters', () => {
    expect(linkPreviewErrors({ opengraph: true, ogTitle: 't'.repeat(200) })).toEqual({});
    expect(linkPreviewErrors({ opengraph: true, ogTitle: 't'.repeat(201) }).ogTitle).toMatch(/at most 200/);
    // Characters outside the BMP count once, as in the API.
    expect(linkPreviewErrors({ opengraph: true, ogTitle: '🎉'.repeat(200) })).toEqual({});
    expect(linkPreviewErrors({ opengraph: true, ogTitle: 't', ogDescription: 'd'.repeat(500) })).toEqual({});
    expect(linkPreviewErrors({ opengraph: true, ogTitle: 't', ogDescription: 'd'.repeat(501) }).ogDescription).toMatch(/at most 500/);
  });

  it('accepts only an https image address', () => {
    const image = (ogImageUrl: string) => linkPreviewErrors({ opengraph: true, ogTitle: 't', ogImageUrl }).ogImageUrl;
    expect(image('https://cdn.example.com/card.png')).toBeUndefined();
    expect(image('')).toBeUndefined();
    for (const bad of ['http://example.com/card.png', '//example.com/card.png', 'card.png', 'javascript:alert(1)', 'data:image/png;base64,AA']) {
      expect(image(bad)).toMatch(/https address/);
    }
    expect(image(`https://cdn.example.com/${'a'.repeat(2048)}`)).toMatch(/at most 2048/);
  });
});
