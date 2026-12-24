import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join, relative, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import type { Plugin, ResolvedConfig } from 'vite';
import { defineConfig } from 'vitest/config';
import { svelte } from '@sveltejs/vite-plugin-svelte';

function readGit(args: string[], cwd: string): string {
  try {
    return execFileSync('git', args, {
      cwd,
      encoding: 'utf8',
      stdio: ['ignore', 'pipe', 'ignore'],
    }).trim();
  } catch {
    return '';
  }
}

function resolveBuildInfo(cwd: string): { commitSha: string; commitTimestamp: string } {
  const commitSha =
    process.env.VITE_COMMIT_SHA?.trim() ||
    readGit(['rev-parse', '--short', 'HEAD'], cwd) ||
    process.env.GITHUB_SHA?.trim().slice(0, 7) ||
    '';
  const commitTimestamp =
    process.env.VITE_COMMIT_TIMESTAMP?.trim() ||
    readGit(['show', '-s', '--format=%cI', 'HEAD'], cwd) ||
    '';
  return { commitSha, commitTimestamp };
}

const configDir = dirname(fileURLToPath(import.meta.url));
const buildInfo = resolveBuildInfo(configDir);

function collectFiles(dir: string, root: string, out: string[]): void {
  for (const entry of readdirSync(dir)) {
    const full = join(dir, entry);
    const st = statSync(full);
    if (st.isDirectory()) {
      collectFiles(full, root, out);
    } else if (st.isFile()) {
      const rel = relative(root, full).split(sep).join('/');
      if (rel !== 'sw.js') {
        out.push(rel);
      }
    }
  }
}

function p4ServiceWorkerPlugin(): Plugin {
  let outDir = 'dist';
  let root = process.cwd();

  return {
    name: 'p4-service-worker',
    apply: 'build',
    configResolved(config: ResolvedConfig) {
      root = config.root;
      outDir = config.build.outDir;
    },
    closeBundle() {
      const distDir = join(root, outDir);
      const files: string[] = [];
      collectFiles(distDir, distDir, files);
      files.sort();

      const hasher = createHash('sha256');
      for (const file of files) {
        hasher.update(file);
        hasher.update(readFileSync(join(distDir, file)));
      }
      const cacheName = `p4-cache-${hasher.digest('hex').slice(0, 12)}`;
      const precacheUrls = ['./', ...files.map((f) => `./${f}`)];

      const sw = `const CACHE_NAME = ${JSON.stringify(cacheName)};
const PRECACHE_URLS = ${JSON.stringify(precacheUrls, null, 2)};

self.addEventListener('install', (event) => {
  event.waitUntil(
    caches.open(CACHE_NAME).then((cache) => cache.addAll(PRECACHE_URLS)),
  );
  self.skipWaiting();
});

self.addEventListener('activate', (event) => {
  event.waitUntil(
    caches
      .keys()
      .then((keys) =>
        Promise.all(
          keys
            .filter((key) => key.startsWith('p4-cache-') && key !== CACHE_NAME)
            .map((key) => caches.delete(key)),
        ),
      )
      .then(() => self.clients.claim()),
  );
});

self.addEventListener('fetch', (event) => {
  const { request } = event;
  if (request.method !== 'GET') return;

  const url = new URL(request.url);
  if (url.origin !== self.location.origin) return;

  if (request.mode === 'navigate') {
    event.respondWith(
      fetch(request)
        .then((response) => {
          if (response.ok && response.type === 'basic') {
            const copy = response.clone();
            caches.open(CACHE_NAME).then((cache) => cache.put('./index.html', copy));
          }
          return response;
        })
        .catch(async () => (await caches.match('./index.html')) ?? Response.error()),
    );
    return;
  }

  event.respondWith(
    caches.match(request).then((cached) => {
      if (cached) return cached;
      return fetch(request).then((response) => {
        if (response.ok && response.type === 'basic') {
          const copy = response.clone();
          caches.open(CACHE_NAME).then((cache) => cache.put(request, copy));
        }
        return response;
      });
    }),
  );
});
`;
      writeFileSync(join(distDir, 'sw.js'), sw, 'utf8');
    },
  };
}

export default defineConfig({
  base: './',
  define: {
    __P4_COMMIT_SHA__: JSON.stringify(buildInfo.commitSha),
    __P4_COMMIT_TIMESTAMP__: JSON.stringify(buildInfo.commitTimestamp),
  },
  plugins: [svelte(), p4ServiceWorkerPlugin()],
  worker: {
    format: 'es',
  },
  test: {
    environment: 'node',
    include: ['src/**/*.test.ts'],
  },
});
