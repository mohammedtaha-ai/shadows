// The product version follows its parts: it rises once per release, by the
// largest change any part made since the previous product release, and not at
// all when no part changed (so a re-run workflow never rises twice).
//
// Usage: node .github/scripts/product-manifest.mjs <previous shadows.json> <.release-please-manifest.json> [out]
// Writes `out` (default release/shadows.json) and prints the product version.
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';

// Part names, keyed by their folder in `.release-please-manifest.json`.
const PARTS = {
  '.': 'core',
  web: 'web',
  'apps/desktop': 'desktop',
  'apps/desktop/sidecar': 'aylul',
  'apps/desktop/hook': 'hook',
};
const FIRST = '0.1.0';
const LEVELS = ['none', 'patch', 'minor', 'major'];

const [previousPath, manifestPath, out = 'release/shadows.json'] = process.argv.slice(2);
if (!previousPath || !manifestPath) {
  console.error('usage: product-manifest.mjs <previous shadows.json> <.release-please-manifest.json> [out]');
  process.exit(2);
}

const parse = (v) => v.split('.').map(Number);

function change(before, after) {
  if (before === undefined) return 'minor';
  const [a, b] = [parse(before), parse(after)];
  if (b[0] !== a[0]) return 'major';
  if (b[1] !== a[1]) return 'minor';
  if (b[2] !== a[2]) return 'patch';
  return 'none';
}

// Below 1.0 a break raises the minor, as release-please's `bump-minor-pre-major` does for parts.
function raise(version, level) {
  const [major, minor, patch] = parse(version);
  if (level === 'major' && major > 0) return `${major + 1}.0.0`;
  if (level === 'major' || level === 'minor') return `${major}.${minor + 1}.0`;
  if (level === 'patch') return `${major}.${minor}.${patch + 1}`;
  return version;
}

const manifest = JSON.parse(readFileSync(manifestPath, 'utf8'));
const parts = {};
for (const [folder, name] of Object.entries(PARTS)) {
  if (manifest[folder] === undefined) {
    console.error(`${manifestPath}: no version for part "${name}" (${folder})`);
    process.exit(1);
  }
  parts[name] = manifest[folder];
}

let version = FIRST;
if (existsSync(previousPath)) {
  const previous = JSON.parse(readFileSync(previousPath, 'utf8'));
  const level = Object.keys(parts)
    .map((name) => change(previous.parts?.[name], parts[name]))
    .reduce((a, b) => (LEVELS.indexOf(b) > LEVELS.indexOf(a) ? b : a), 'none');
  version = raise(previous.version, level);
}

const commit = process.env.GITHUB_SHA || execFileSync('git', ['rev-parse', 'HEAD'], { encoding: 'utf8' }).trim();
mkdirSync(dirname(out), { recursive: true });
writeFileSync(out, `${JSON.stringify({ version, commit, parts }, null, 2)}\n`);
console.log(version);
