import { threatName } from './threats';

it.each([
  ['MALWARE', 'malware'],
  ['SOCIAL_ENGINEERING', 'phishing'],
  ['UNWANTED_SOFTWARE', 'unwanted software'],
  ['SOMETHING_NEW', 'SOMETHING_NEW'],
])('names %s as %s', (type, name) => {
  expect(threatName(type)).toBe(name);
});
