import { destinationError } from './destination';

describe('destinationError', () => {
  it.each(['https://example.com/a?b=c', 'http://example.com', 'myapp://open'])('accepts %s', (dest) => {
    expect(destinationError(dest)).toBeUndefined();
  });

  it.each(['//example.com/x', 'example.com', '/path'])('asks for a full address instead of %s', (dest) => {
    expect(destinationError(dest)).toMatch(/full address/);
  });

  it.each([undefined, '', '  '])('requires a value', (dest) => {
    expect(destinationError(dest)).toMatch(/required/);
  });
});
