import '@testing-library/jest-dom/vitest';

// Testing Library advances fake timers only if it finds them under this name.
Object.assign(globalThis, { jest: vi });
