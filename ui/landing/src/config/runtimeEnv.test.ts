import { getSalesEmail, DEFAULT_SALES_EMAIL } from './runtimeEnv';

describe('getSalesEmail', () => {
  const originalEnv = process.env.REACT_APP_SALES_EMAIL;

  afterEach(() => {
    delete window.__APP_ENV__;
    if (originalEnv === undefined) delete process.env.REACT_APP_SALES_EMAIL;
    else process.env.REACT_APP_SALES_EMAIL = originalEnv;
  });

  it('defaults to the Shortas sales address when nothing is set', () => {
    delete process.env.REACT_APP_SALES_EMAIL;
    expect(getSalesEmail()).toBe(DEFAULT_SALES_EMAIL);
    expect(DEFAULT_SALES_EMAIL).toBe('sales@shortas.com');
  });

  it('falls back to the default when the runtime value is empty', () => {
    delete process.env.REACT_APP_SALES_EMAIL;
    window.__APP_ENV__ = { REACT_APP_SALES_EMAIL: '' };
    expect(getSalesEmail()).toBe(DEFAULT_SALES_EMAIL);
  });

  it('uses the runtime value from env.js', () => {
    window.__APP_ENV__ = { REACT_APP_SALES_EMAIL: 'hello@example.com' };
    expect(getSalesEmail()).toBe('hello@example.com');
  });

  it('uses the build-time value when no runtime value is set', () => {
    process.env.REACT_APP_SALES_EMAIL = 'build@example.com';
    expect(getSalesEmail()).toBe('build@example.com');
  });
});
