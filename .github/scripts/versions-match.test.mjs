import { test } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, mkdirSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const script = join(dirname(fileURLToPath(import.meta.url)), 'versions-match.mjs');

const pkg = (name, v) => JSON.stringify({ name, version: v }, null, 2);
const lock = (name, v) =>
  JSON.stringify({ name, version: v, lockfileVersion: 3, packages: { '': { name, version: v } } }, null, 2);
const cargoLock = (name, v) =>
  `version = 4\n\n[[package]]\nname = "other"\nversion = "9.9.9"\n\n[[package]]\nname = "${name}"\nversion = "${v}"\n`;

function fixture(overrides = {}) {
  const root = mkdtempSync(join(tmpdir(), 'versions-match-'));
  const files = {
    '.release-please-manifest.json': JSON.stringify({
      '.': '0.1.0', web: '0.1.0', 'apps/desktop': '0.1.0',
      'apps/desktop/sidecar': '0.1.0', 'apps/desktop/hook': '0.1.0',
    }),
    'Cargo.toml': '[workspace]\nmembers = ["crates/*"]\n\n[workspace.package]\nversion = "0.1.0"\nedition = "2024"\n',
    'Cargo.lock': cargoLock('shadows-core', '0.1.0'),
    'web/package.json': pkg('web', '0.1.0'),
    'web/package-lock.json': lock('web', '0.1.0'),
    'apps/desktop/package.json': pkg('shadows-desktop', '0.1.0'),
    'apps/desktop/package-lock.json': lock('shadows-desktop', '0.1.0'),
    'apps/desktop/src-tauri/tauri.conf.json': JSON.stringify({ productName: 'Shadows', version: '0.1.0' }),
    'apps/desktop/src-tauri/Cargo.toml': '[package]\nname = "shadows-desktop"\nversion = "0.1.0"\n\n[dependencies]\nserde = { version = "1" }\n',
    'apps/desktop/src-tauri/Cargo.lock': cargoLock('shadows-desktop', '0.1.0'),
    'apps/desktop/sidecar/package.json': pkg('aylul-sidecar', '0.1.0'),
    'apps/desktop/sidecar/package-lock.json': lock('aylul-sidecar', '0.1.0'),
    'apps/desktop/hook/Cargo.toml': '[package]\nname = "aylul-hook"\nversion = "0.1.0"\n',
    'apps/desktop/hook/Cargo.lock': cargoLock('aylul-hook', '0.1.0'),
    ...overrides,
  };
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), text);
  }
  return root;
}

function run(root) {
  try {
    const stdout = execFileSync(process.execPath, [script, root], { encoding: 'utf8', stdio: 'pipe' });
    return { code: 0, out: stdout };
  } catch (error) {
    return { code: error.status, out: `${error.stdout}${error.stderr}` };
  }
}

test('equal manifests pass', () => {
  const result = run(fixture());
  assert.equal(result.code, 0, result.out);
});

test('a desktop tauri.conf.json at another version fails naming that file', () => {
  const result = run(fixture({
    'apps/desktop/src-tauri/tauri.conf.json': JSON.stringify({ productName: 'Shadows', version: '0.2.0' }),
  }));
  assert.equal(result.code, 1);
  assert.match(result.out, /apps\/desktop\/src-tauri\/tauri\.conf\.json/);
});

test('web/package.json at 0.0.0 against 0.1.0 fails', () => {
  const result = run(fixture({ 'web/package.json': pkg('web', '0.0.0') }));
  assert.equal(result.code, 1);
  assert.match(result.out, /web\/package\.json.*0\.0\.0/);
});

test('a root Cargo.lock behind the core part fails naming Cargo.lock', () => {
  const result = run(fixture({
    '.release-please-manifest.json': JSON.stringify({
      '.': '0.2.0', web: '0.1.0', 'apps/desktop': '0.1.0',
      'apps/desktop/sidecar': '0.1.0', 'apps/desktop/hook': '0.1.0',
    }),
    'Cargo.toml': '[workspace.package]\nversion = "0.2.0"\n',
  }));
  assert.equal(result.code, 1);
  assert.match(result.out, /(^|\s)Cargo\.lock/m);
  assert.doesNotMatch(result.out, /(^|\s)Cargo\.toml/m);
});
