import { pathSegments, routeAddress } from './routeAddress';

describe('routeAddress', () => {
  it.each([
    ['both parts', 'sho.rt', 'abc', 'sho.rt/abc'],
    ['a leading slash', 'sho.rt', '/abc', 'sho.rt/abc'],
    ['no domain', null, '/abc', 'abc'],
    ['no path', 'sho.rt', undefined, 'sho.rt'],
    ['only a slash as the path', 'sho.rt', '/', 'sho.rt'],
    ['neither', null, null, ''],
  ])('handles %s', (_, domain, path, full) => {
    expect(routeAddress(domain, path).full).toBe(full);
  });
});

describe('pathSegments', () => {
  it('keeps each slash with the segment before it', () => {
    expect(pathSegments('clients/northwind/summer-lookbook')).toEqual(['clients/', 'northwind/', 'summer-lookbook']);
  });

  it.each(['abc', 'a/b/', 'a//b', ''])('loses no character of "%s"', (path) => {
    expect(pathSegments(path).join('')).toBe(path);
  });
});
