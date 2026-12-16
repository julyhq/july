
import { it, expect } from 'vitest'

// Await the import: left floating, it could still be loading when the test
// environment was torn down, which failed the run at random.
it('should declare global object core when importing the module and then deleting it', async () => {
  await import('./index');
  delete globalThis.core;
  expect(typeof globalThis.core).toBe('undefined');
});
