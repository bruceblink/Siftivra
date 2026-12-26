import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtemp, mkdir, readFile, rm, writeFile } from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { collectPairs, pairOrder, requestRange, sameWindow, validateSettings } from './collect_native_startup_pairs.mjs';

const ready = { siftivra_url: 'http://127.0.0.1:55559', latestnews_url: 'http://localhost:55559',
  sources: 30, items: 120, fixture_sha256: 'a'.repeat(64) };
function config(root) {
  return { kind: 'cold', pairs: 2, timeout_ms: 1000, siftivra_binary: '/test/siftivra',
    latestnews_build: '/test/latestnews', ready_file: '/test/ready.json', request_log: '/test/requests.jsonl',
    out: path.join(root, 'out'), proxy_url: 'http://127.0.0.1:55560', width: 1280, height: 850,
    theme: 'light', apps: Object.fromEntries(['latestnews', 'siftivra'].map(app => [app,
      { commit: 'b'.repeat(40), lock_sha256: 'c'.repeat(64), binary_sha256: 'd'.repeat(64) }])) };
}

test('only paired loopback services and alternating orders are accepted', () => {
  const settings = config('/tmp');
  assert.equal(validateSettings(settings, ready).port, 55559);
  assert.throws(() => validateSettings({ ...settings, proxy_url: 'http://example.com:55560' }, ready));
  assert.throws(() => validateSettings(settings, { ...ready, latestnews_url: 'https://example.com' }));
  assert.throws(() => validateSettings({ ...settings, apps: { ...settings.apps,
    siftivra: { commit: 'b'.repeat(40), lock_sha256: 'c'.repeat(64) } } }, ready));
  assert.deepEqual(pairOrder(0), ['latestnews', 'siftivra']);
  assert.deepEqual(pairOrder(1), ['siftivra', 'latestnews']);
  assert.throws(() => requestRange(2, [{ sequence: 1 }], 'siftivra'));
  assert.throws(() => requestRange(1, [{ sequence: 3 }], 'siftivra'));
});

test('window comparison checks requested dimensions, theme, scale and title', () => {
  const settings = config('/tmp');
  const window = { width: 1280, height: 850, theme: 'light', scale: 2,
    item_count: 120, first_title: 'Synthetic article 000001' };
  assert.equal(sameWindow(window, window, settings), true);
  for (const change of [{ width: 900 }, { height: 800 }, { theme: 'dark' }, { scale: 0 },
    { scale: Infinity }, { first_title: 'another article' }, { item_count: 40 }]) {
    const changed = { ...window, ...change };
    assert.equal(sameWindow(window, changed, settings), false);
  }
  const wrongSize = { ...window, width: 1000 };
  assert.equal(sameWindow(wrongSize, wrongSize, settings), false);
  assert.equal(sameWindow({ ...window, scale: 1 }, window, settings), false);
});

test('cold profiles are new and warm profiles are reused after separate warmups', async () => {
  for (const kind of ['cold', 'warm']) {
    const root = await mkdtemp(path.join(os.tmpdir(), 's3-pairs-test-'));
    const calls = [], log = [];
    try {
      const settings = { ...config(root), kind };
      const report = await collectPairs(settings, ready, {
        events: async () => [...log],
        openFeedWindow: async (app, _, profile) => {
          calls.push({ app, profile });
          log.push({ sequence: log.length + 1, client: app, route: '/api/v1/sources/batch', status: 200,
            body_complete: true, sources: 30, items: 120 });
          return { pid: calls.length, ready: { width: 1280, height: 850, scale: 2, theme: 'light',
            item_count: 120, first_title: 'Synthetic article 000001' }, close: async () => ({ graceful: true, exit_code: 0 }) };
        },
        resources: async (_, directory) => {
          await writeFile(path.join(directory, 'cpu.json'), '{}');
          await mkdir(path.join(directory, 'footprint'));
          await writeFile(path.join(directory, 'footprint', 'capture.json'), '{}');
          return { cpu_percent: 1, phys_footprint_bytes: 123 };
        },
      });
      assert.equal(report.status, 'collected');
      assert.equal(report.pairs.length, 2);
      assert.deepEqual(report.pairs.map(pair => pair.order), [pairOrder(0), pairOrder(1)]);
      assert.ok(report.pairs.every(pair => pair.same_window));
      const profiles = app => calls.filter(call => call.app === app).map(call => call.profile);
      for (const app of ['siftivra', 'latestnews']) {
        assert.equal(new Set(profiles(app)).size, kind === 'cold' ? 2 : 1);
        assert.equal(profiles(app).length, kind === 'cold' ? 2 : 3);
      }
      assert.ok(report.attempts.every(attempt => attempt.artifacts.length >= 1));
      assert.equal(report.first_visible_ms, null);
      assert.equal(JSON.parse(await readFile(path.join(settings.out, 'manifest.json'), 'utf8')).status, 'collected');
    } finally { await rm(root, { recursive: true, force: true }); }
  }
});

test('failed readiness closes the window and records an incomplete run', async () => {
  const root = await mkdtemp(path.join(os.tmpdir(), 's3-pairs-test-'));
  let closed = 0;
  try {
    const report = await collectPairs({ ...config(root), pairs: 1 }, ready, {
      events: async () => [],
      openFeedWindow: async () => ({ pid: 1, ready: { item_count: 0 }, close: async () => { closed++; } }),
    });
    assert.equal(report.status, 'incomplete');
    assert.equal(closed, 2);
    assert.ok(report.attempts.every(attempt => attempt.status === 'failed'));
  } finally { await rm(root, { recursive: true, force: true }); }
});

test('interruption closes the active window and prevents the next launch', async () => {
  const root = await mkdtemp(path.join(os.tmpdir(), 's3-pairs-test-'));
  let signal = null, opened = 0, closed = 0;
  try {
    const report = await collectPairs(config(root), ready, {
      events: async () => [], stopRequested: () => signal,
      openFeedWindow: async () => {
        opened++;
        signal = 'SIGTERM';
        return { pid: 1, ready: { item_count: 120, first_title: 'Synthetic article 000001' },
          close: async () => { closed++; return { graceful: true, exit_code: 0 }; } };
      },
    });
    assert.equal(report.status, 'interrupted');
    assert.equal(report.stop_signal, 'SIGTERM');
    assert.equal(opened, 1);
    assert.equal(closed, 1);
    assert.equal(report.attempts.length, 1);
    assert.equal(JSON.parse(await readFile(path.join(root, 'out', 'manifest.json'), 'utf8')).status, 'interrupted');
  } finally { await rm(root, { recursive: true, force: true }); }
});
