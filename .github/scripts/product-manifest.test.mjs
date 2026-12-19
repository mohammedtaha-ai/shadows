import { test } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const script = join(dirname(fileURLToPath(import.meta.url)), 'product-manifest.mjs');
const base = { core: '0.1.0', web: '0.1.0', desktop: '0.1.0', aylul: '0.1.0', hook: '0.1.0' };
const paths = { core: '.', web: 'web', desktop: 'apps/desktop', aylul: 'apps/desktop/sidecar', hook: 'apps/desktop/hook' };

function run({ previous, parts }) {
  const dir = mkdtempSync(join(tmpdir(), 'product-manifest-'));
  const prevPath = join(dir, 'previous.json');
  if (previous) writeFileSync(prevPath, JSON.stringify(previous));
  const manifest = Object.fromEntries(Object.entries(parts).map(([part, v]) => [paths[part], v]));
  const manifestPath = join(dir, 'manifest.json');
  writeFileSync(manifestPath, JSON.stringify(manifest));
  const out = join(dir, 'shadows.json');
  const printed = execFileSync(process.execPath, [script, prevPath, manifestPath, out], {
    encoding: 'utf8',
    env: { ...process.env, GITHUB_SHA: 'abc123' },
  }).trim();
  return { printed, written: JSON.parse(readFileSync(out, 'utf8')) };
}

const release = (version, parts) => ({ version, commit: 'old', parts });

test('with no previous release the product is 0.1.0', () => {
  assert.equal(run({ parts: base }).printed, '0.1.0');
});

test('a web minor raises the product minor', () => {
  assert.equal(run({ previous: release('0.1.0', base), parts: { ...base, web: '0.2.0' } }).printed, '0.2.0');
});

test('a core patch alone raises the product patch', () => {
  assert.equal(run({ previous: release('0.1.0', base), parts: { ...base, core: '0.1.1' } }).printed, '0.1.1');
});

test('several parts raise the product once, by the largest change', () => {
  const parts = { ...base, core: '0.1.1', web: '0.2.0', desktop: '0.1.1' };
  assert.equal(run({ previous: release('0.3.4', base), parts }).printed, '0.4.0');
});

test('a re-run with the same part versions changes nothing', () => {
  const parts = { ...base, web: '0.2.0' };
  assert.equal(run({ previous: release('0.2.0', parts), parts }).printed, '0.2.0');
});

test('the output lists all five parts and the commit', () => {
  const { written } = run({ parts: base });
  assert.deepEqual(written, { version: '0.1.0', commit: 'abc123', parts: base });
});
