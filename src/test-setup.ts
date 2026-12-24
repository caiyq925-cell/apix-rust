import { cleanup } from '@testing-library/react';
import { afterEach, vi } from 'vitest';

vi.setConfig({ testTimeout: 20000 });

afterEach(() => {
  cleanup();
});
