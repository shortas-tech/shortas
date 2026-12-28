import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import react from '@vitejs/plugin-react';
import type { Plugin } from 'vite';
import { defineConfig } from 'vitest/config';

/** The list of the build's files, which infra/aws/scripts/publish-site.sh reads. */
const assetManifest = (): Plugin => ({
  name: 'asset-manifest',
  // Here, and not in generateBundle, the source maps are listed too.
  writeBundle({ dir }, bundle) {
    const files = Object.fromEntries(Object.keys(bundle).map((file) => [file, `/${file}`]));
    writeFileSync(join(dir!, 'asset-manifest.json'), JSON.stringify({ files }, null, 2));
  },
});

export default defineConfig({
  plugins: [react(), assetManifest()],
  envPrefix: 'REACT_APP_',
  server: { port: Number(process.env.PORT) || 3000, proxy: { '/api': 'http://localhost:8080' } },
  build: {
    outDir: 'build',
    // The AWS sites and nginx keep what is in static/ for good: its names have hashes.
    assetsDir: 'static',
    sourcemap: true,
    target: ['chrome80', 'firefox121', 'safari16.6'],
  },
  test: {
    environment: 'jsdom',
    globals: true,
    mockReset: true,
    setupFiles: './src/setupTests.ts',
  },
});
