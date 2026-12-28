import { captureUpgradeIntent, peekUpgradeIntent, takeUpgradeIntent } from './upgradeIntent';

beforeEach(() => { sessionStorage.clear(); });

describe('upgrade intent', () => {
  it('is captured from ?upgrade= and consumed once', () => {
    captureUpgradeIntent('?upgrade=pro&utm_source=landing');
    expect(peekUpgradeIntent()).toBe('pro');
    expect(takeUpgradeIntent()).toBe('pro');
    expect(takeUpgradeIntent()).toBeNull();
  });

  it('ignores a missing or malformed plan', () => {
    captureUpgradeIntent('?utm_source=landing');
    captureUpgradeIntent('?upgrade=<script>');
    captureUpgradeIntent('?upgrade=');
    expect(peekUpgradeIntent()).toBeNull();
  });

  it('keeps an earlier intent when a later page has none', () => {
    captureUpgradeIntent('?upgrade=pro');
    captureUpgradeIntent('?state=abc&code=xyz'); // back from Keycloak
    expect(peekUpgradeIntent()).toBe('pro');
  });
});
