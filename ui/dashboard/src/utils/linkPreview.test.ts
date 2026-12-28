import { linkPreviewErrors } from './linkPreview';

describe('linkPreviewErrors', () => {
  it('needs nothing while OpenGraph is off', () => {
    expect(linkPreviewErrors({ opengraph: false })).toEqual({});
  });

  it('needs a title while OpenGraph is on', () => {
    expect(linkPreviewErrors({ opengraph: true }).og_title).toMatch(/title is required/);
    expect(linkPreviewErrors({ opengraph: true, og_title: '   ' }).og_title).toMatch(/title is required/);
    expect(linkPreviewErrors({ opengraph: true, og_title: 'Spring sale' })).toEqual({});
  });

  it('limits title and description length in characters', () => {
    expect(linkPreviewErrors({ opengraph: true, og_title: 't'.repeat(200) })).toEqual({});
    expect(linkPreviewErrors({ opengraph: true, og_title: 't'.repeat(201) }).og_title).toMatch(/at most 200/);
    // Characters outside the BMP count once, as in the API.
    expect(linkPreviewErrors({ opengraph: true, og_title: '🎉'.repeat(200) })).toEqual({});
    expect(linkPreviewErrors({ opengraph: true, og_title: 't', og_description: 'd'.repeat(500) })).toEqual({});
    expect(linkPreviewErrors({ opengraph: true, og_title: 't', og_description: 'd'.repeat(501) }).og_description).toMatch(/at most 500/);
  });

  it('accepts only an https image address', () => {
    const image = (og_image_url: string) => linkPreviewErrors({ opengraph: true, og_title: 't', og_image_url }).og_image_url;
    expect(image('https://cdn.example.com/card.png')).toBeUndefined();
    expect(image('')).toBeUndefined();
    for (const bad of ['http://example.com/card.png', '//example.com/card.png', 'card.png', 'javascript:alert(1)', 'data:image/png;base64,AA']) {
      expect(image(bad)).toMatch(/https address/);
    }
    expect(image(`https://cdn.example.com/${'a'.repeat(2048)}`)).toMatch(/at most 2048/);
  });
});
