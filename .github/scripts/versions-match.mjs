// Every manifest of a part must carry the version release-please recorded for
// that part in `.release-please-manifest.json`, the only file the tool owns.
// A version edited by hand, or a lockfile the release left behind, fails here.
//
// Usage: node .github/scripts/versions-match.mjs [repository root]
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const root = process.argv[2] ?? process.cwd();

// Each part's manifests, keyed by its folder in `.release-please-manifest.json`.
const PARTS = {
  '.': [
    ['Cargo.toml', (t) => tomlVersion(t, 'workspace.package')],
    ['Cargo.lock', (t) => lockVersion(t, 'shadows-core')],
  ],
  web: [
    ['web/package.json', jsonVersion],
    ['web/package-lock.json', npmLockVersion],
  ],
  'apps/desktop': [
    ['apps/desktop/package.json', jsonVersion],
    ['apps/desktop/package-lock.json', npmLockVersion],
    ['apps/desktop/src-tauri/tauri.conf.json', jsonVersion],
    ['apps/desktop/src-tauri/Cargo.toml', (t) => tomlVersion(t, 'package')],
    ['apps/desktop/src-tauri/Cargo.lock', (t) => lockVersion(t, 'shadows-desktop')],
  ],
  'apps/desktop/sidecar': [
    ['apps/desktop/sidecar/package.json', jsonVersion],
    ['apps/desktop/sidecar/package-lock.json', npmLockVersion],
  ],
  'apps/desktop/hook': [
    ['apps/desktop/hook/Cargo.toml', (t) => tomlVersion(t, 'package')],
    ['apps/desktop/hook/Cargo.lock', (t) => lockVersion(t, 'aylul-hook')],
  ],
};

function jsonVersion(text) {
  return JSON.parse(text).version;
}

function npmLockVersion(text) {
  const lock = JSON.parse(text);
  const own = lock.packages?.['']?.version;
  return own !== undefined && own !== lock.version ? `${lock.version} / ${own}` : lock.version;
}

// The `version` key directly under the `[section]` header.
function tomlVersion(text, section) {
  let inside = false;
  for (const raw of text.split(/\r?\n/)) {
    const line = raw.trim();
    const header = line.match(/^\[([^\]]+)\]$/);
    if (header) {
      inside = header[1].trim() === section;
      continue;
    }
    const version = inside && line.match(/^version\s*=\s*"([^"]+)"/);
    if (version) return version[1];
  }
  return undefined;
}

// The version of the `[[package]]` entry with this name.
function lockVersion(text, name) {
  for (const block of text.split(/\r?\n(?=\[\[package\]\])/)) {
    if (block.match(/^name\s*=\s*"([^"]+)"/m)?.[1] === name) {
      return block.match(/^version\s*=\s*"([^"]+)"/m)?.[1];
    }
  }
  return undefined;
}

const expected = JSON.parse(readFileSync(join(root, '.release-please-manifest.json'), 'utf8'));
const mismatches = [];
for (const [part, manifests] of Object.entries(PARTS)) {
  const want = expected[part];
  if (want === undefined) {
    mismatches.push(`.release-please-manifest.json: no version for part "${part}"`);
    continue;
  }
  for (const [path, read] of manifests) {
    let found;
    try {
      found = read(readFileSync(join(root, path), 'utf8'));
    } catch (error) {
      found = `unreadable (${error.code ?? error.message})`;
    }
    if (found !== want) mismatches.push(`${path}: ${found ?? 'no version'}, expected ${want} (part "${part}")`);
  }
}

if (mismatches.length > 0) {
  for (const line of mismatches) console.error(line);
  process.exit(1);
}
console.log('every manifest of every part agrees with .release-please-manifest.json');
