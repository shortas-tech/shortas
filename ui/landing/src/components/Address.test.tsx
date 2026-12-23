import { render } from '@testing-library/react';
import Address from './Address';

const breaks = (address: string) => {
  const { container } = render(<Address>{address}</Address>);
  expect(container).toHaveTextContent(address);
  return container.innerHTML.split('<wbr>');
};

describe('Address', () => {
  it('can wrap before dots, slashes and @, but not inside "https://"', () => {
    expect(breaks('https://apps.apple.com/app')).toEqual(['https://apps', '.apple', '.com', '/app']);
    expect(breaks('sara@agency.example')).toEqual(['sara', '@agency', '.example']);
  });

  it('leaves a path whole', () => {
    expect(breaks('/newsletter')).toEqual(['/newsletter']);
  });
});
