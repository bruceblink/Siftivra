#!/usr/bin/env node
// Collect native startup resource evidence. Readiness is a UI data check, not a display timestamp.
import { createHash } from 'node:crypto';
import { createReadStream } from 'node:fs';
import { execFile } from 'node:child_process';
import { promisify } from 'node:util';
import { readFile, writeFile, mkdir, readdir, rename } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { performance } from 'node:perf_hooks';

const execute = promisify(execFile);
const toolsDir = path.dirname(fileURLToPath(import.meta.url));
const apps = ['latestnews', 'siftivra'];
const sha = bytes => createHash('sha256').update(bytes).digest('hex');

async function fileSha(file) {
  const hash = createHash('sha256');
  for await (const chunk of createReadStream(file)) hash.update(chunk);
  return hash.digest('hex');
}

function requireCondition(condition, message) {
  if (!condition) throw new Error(message);
}

function absolute(value) {
  return typeof value === 'string' && path.isAbsolute(value);
}

export function validateSettings(config, ready) {
  requireCondition(['cold', 'warm'].includes(config.kind), 'kind must be cold or warm');
  requireCondition(Number.isInteger(config.pairs) && config.pairs >= 1 && config.pairs <= 100, 'pairs must be 1–100');
  for (const key of ['siftivra_binary', 'latestnews_build', 'ready_file', 'request_log', 'out']) {
    requireCondition(absolute(config[key]), `${key} must be an absolute path`);
  }
  for (const app of apps) {
    const info = config.apps?.[app];
    requireCondition(/^[a-f0-9]{40}$/.test(info?.commit ?? '') && /^[a-f0-9]{64}$/.test(info?.lock_sha256 ?? ''),
      `${app} requires a commit and lock SHA-256`);
  }
  requireCondition(/^[a-f0-9]{64}$/.test(config.apps.siftivra.binary_sha256 ?? ''),
    'Siftivra requires a binary SHA-256');
  if (config.display_evidence !== undefined) {
    requireCondition(absolute(config.display_evidence), 'display_evidence must be an absolute path');
  }
  const url = new URL(config.proxy_url);
  requireCondition(url.protocol === 'http:' && ['127.0.0.1', 'localhost'].includes(url.hostname)
    && url.port && !url.username && !url.password && url.pathname === '/' && !url.search && !url.hash,
  'proxy must be an HTTP loopback address');
  const base = new URL(ready.siftivra_url);
  requireCondition(base.protocol === 'http:' && base.hostname === '127.0.0.1' && base.port
    && base.pathname === '/' && !base.search && !base.hash && !base.username && !base.password
    && ready.latestnews_url === `http://localhost:${base.port}` && ready.sources === 30 && ready.items === 120
    && /^[a-f0-9]{64}$/.test(ready.fixture_sha256 ?? ''), 'expected paired 30-source loopback service');
  requireCondition(Number.isInteger(config.width) && config.width >= 960 && Number.isInteger(config.height)
    && config.height >= 640 && ['light', 'dark'].includes(config.theme), 'invalid window settings');
  requireCondition(Number.isInteger(config.timeout_ms) && config.timeout_ms >= 1000 && config.timeout_ms <= 120000,
    'timeout_ms must be 1000–120000');
  return { ...config, port: Number(base.port) };
}

export function pairOrder(index) {
  return index % 2 === 0 ? [...apps] : [...apps].reverse();
}

export function sameWindow(first, second, settings) {
  if (!first || !second) return false;
  return [first, second].every(window => window.width === settings.width && window.height === settings.height
    && window.theme === settings.theme && Number.isFinite(window.scale) && window.scale > 0
    && window.item_count === 120 && typeof window.first_title === 'string' && window.first_title.length > 0)
    && first.scale === second.scale && first.first_title === second.first_title;
}

export function requestRange(before, after, app) {
  requireCondition((after.at(-1)?.sequence ?? 0) >= before, 'request log was truncated');
  const events = after.filter(event => event.sequence > before);
  if (!events.length) return { first: null, last: null, events: 0, client_events: 0, feed_responses: 0 };
  requireCondition(events.every((event, index) => event.sequence === before + index + 1), 'request log sequence gap');
  return { first: events[0].sequence, last: events.at(-1).sequence, events: events.length,
    client_events: events.filter(event => event.client === app).length,
    feed_responses: events.filter(event => event.client === app && event.route === '/api/v1/sources/batch'
      && event.status === 200 && event.body_complete && event.sources === 30 && event.items === 120).length };
}

async function readEvents(file) {
  const text = await readFile(file, 'utf8');
  // The server may be in the middle of appending its last line.
  return text.split('\n').slice(0, -1).filter(Boolean).map(line => JSON.parse(line));
}

async function sampleResources(pid, directory) {
  const cpu = path.join(directory, 'cpu.json');
  const footprint = path.join(directory, 'footprint');
  await execute('python3', ['-B', path.join(toolsDir, 'capture_native_cpu.py'), '--pid', String(pid), '--seconds', '1', '--out', cpu],
    { timeout: 20000 });
  await execute('python3', ['-B', path.join(toolsDir, 'capture_native_footprint.py'), '--pid', String(pid), '--out', footprint],
    { timeout: 60000 });
  const capture = JSON.parse(await readFile(path.join(footprint, 'capture.json'), 'utf8'));
  requireCondition(capture.status === 'ok' && capture.root_pid === pid, 'footprint root mismatch');
  return { cpu_percent: JSON.parse(await readFile(cpu, 'utf8')).metrics.cpu_percent,
    phys_footprint_bytes: capture.metric.value };
}

async function artifacts(directory, relative = '') {
  const entries = await readdir(path.join(directory, relative), { withFileTypes: true });
  const result = [];
  for (const entry of entries) {
    const name = path.join(relative, entry.name);
    if (entry.isDirectory()) result.push(...await artifacts(directory, name));
    else if (entry.isFile()) result.push({ path: name, sha256: sha(await readFile(path.join(directory, name))) });
  }
  return result.sort((a, b) => a.path.localeCompare(b.path));
}

async function collectAttempt(app, name, profile, warmup, options) {
  const { settings, openFeedWindow, resources, events, checkStop } = options;
  checkStop();
  const directory = path.join(settings.out, name);
  await mkdir(directory);
  if (!profile) {
    profile = path.join(directory, 'profile');
    await mkdir(profile);
  }
  const beforeEvents = await events(settings.request_log);
  const before = beforeEvents.at(-1)?.sequence ?? 0;
  const attempt = { app, name, warmup, status: 'failed', profile, pid: null, ready: null,
    started_at: new Date().toISOString(), resources: null, requests: null, close: null };
  let window;
  const started = performance.now();
  try {
    checkStop();
    window = await openFeedWindow(app, settings, profile, settings.timeout_ms);
    attempt.pid = window.pid;
    attempt.ready = window.ready;
    attempt.data_ready_elapsed_ms = performance.now() - started;
    checkStop();
    requireCondition(window.ready.item_count === 120 && typeof window.ready.first_title === 'string'
      && window.ready.first_title.length > 0, 'Feed content was not verified');
    if (!warmup) attempt.resources = await resources(window.pid, directory);
    checkStop();
    attempt.status = 'ok';
  } catch (error) {
    attempt.reason = String(error.message ?? error);
  } finally {
    if (window) {
      try {
        attempt.close = await window.close();
        if (attempt.close?.graceful !== true || attempt.close.exit_code !== 0) {
          attempt.status = 'failed';
          attempt.reason = 'window did not exit gracefully';
        }
      } catch (error) {
        attempt.status = 'failed';
        attempt.close = { error: String(error.message ?? error) };
      }
    }
    try {
      const after = await events(settings.request_log);
      attempt.requests = requestRange(before, after, app);
      if (attempt.requests.client_events !== attempt.requests.events) {
        attempt.status = 'failed';
        attempt.request_error = 'request log contains another client';
      }
      if ((settings.kind === 'cold' || warmup) && attempt.requests.feed_responses < 1) {
        attempt.status = 'failed';
        attempt.request_error = 'no complete synthetic Feed response recorded';
      }
      const requestFile = path.join(directory, 'requests.jsonl');
      const rows = after.filter(event => event.sequence > before);
      await writeFile(requestFile, rows.map(row => JSON.stringify(row)).join('\n') + (rows.length ? '\n' : ''));
    } catch (error) {
      attempt.status = 'failed';
      attempt.request_error = String(error.message ?? error);
    }
    // Profiles can contain application caches. Hash evidence files only.
    attempt.artifacts = [];
    for (const entry of ['cpu.json', 'requests.jsonl', 'footprint']) {
      try {
        const file = path.join(directory, entry);
        if (entry === 'footprint') {
          attempt.artifacts.push(...(await artifacts(file)).map(item => ({ ...item, path: `footprint/${item.path}` })));
        } else attempt.artifacts.push({ path: entry, sha256: sha(await readFile(file)) });
      } catch (error) {
        if (error.code !== 'ENOENT') throw error;
      }
    }
    attempt.ended_at = new Date().toISOString();
  }
  return { attempt, profile };
}

export async function collectPairs(config, ready, dependencies) {
  const settings = validateSettings(config, ready);
  const { openFeedWindow, resources = sampleResources, events = readEvents, stopRequested = () => null } = dependencies;
  const checkStop = () => requireCondition(!stopRequested(), 'collection interrupted');
  await mkdir(settings.out, { recursive: false });
  const profiles = {};
  const manifest = { version: 1, kind: settings.kind, fixture_sha256: ready.fixture_sha256,
    apps: settings.apps, config: settings, provenance: dependencies.provenance ?? null,
    requested_pairs: settings.pairs, requested_window: { width: settings.width,
      height: settings.height, theme: settings.theme }, attempts: [], pairs: [], status: 'running',
    first_visible_ms: null, input_to_present_ms: null, s3_acceptance: 'NOT_EVALUATED' };
  const save = async () => {
    const temporary = path.join(settings.out, 'manifest.tmp');
    await writeFile(temporary, JSON.stringify(manifest, null, 2) + '\n');
    await rename(temporary, path.join(settings.out, 'manifest.json'));
  };
  await save();
  async function run(app, name, profile, warmup = false) {
    const result = await collectAttempt(app, name, profile, warmup, { settings, openFeedWindow, resources, events, checkStop });
    manifest.attempts.push(result.attempt);
    await save();
    return result;
  }

  try {
    if (settings.kind === 'warm') {
      for (const app of apps) {
        const warmup = await run(app, `warmup-${app}`, null, true);
        requireCondition(warmup.attempt.status === 'ok', `${app} warmup failed`);
        profiles[app] = warmup.profile;
      }
    }
    for (let index = 0; index < settings.pairs; index++) {
      checkStop();
      const order = pairOrder(index);
      const pair = { index: index + 1, order, attempts: [], same_window: false };
      for (const app of order) {
        const result = await run(app, `pair-${String(index + 1).padStart(3, '0')}-${app}`, profiles[app]);
        pair.attempts.push(result.attempt.name);
        if (result.attempt.close?.error) throw new Error(`${app} could not be closed`);
      }
      const attempts = pair.attempts.map(name => manifest.attempts.find(attempt => attempt.name === name));
      const [first, second] = attempts.map(attempt => attempt.ready);
      pair.same_window = sameWindow(first, second, settings);
      manifest.pairs.push(pair);
      await save();
    }
    manifest.status = manifest.attempts.every(attempt => attempt.status === 'ok')
      && manifest.pairs.every(pair => pair.same_window) ? 'collected' : 'incomplete';
  } catch (error) {
    manifest.status = stopRequested() ? 'interrupted' : 'incomplete';
    manifest.reason = String(error.message ?? error);
  }
  if (stopRequested()) {
    manifest.status = 'interrupted';
    manifest.stop_signal = stopRequested();
  }
  await save();
  return manifest;
}

async function main() {
  requireCondition(process.argv.length === 3 && absolute(process.argv[2]),
    'usage: node collect_native_startup_pairs.mjs /absolute/config.json');
  const config = { pairs: 10, timeout_ms: 30000, ...JSON.parse(await readFile(process.argv[2], 'utf8')) };
  requireCondition(absolute(config.ready_file), 'ready_file must be an absolute path');
  const ready = JSON.parse(await readFile(config.ready_file, 'utf8'));
  validateSettings(config, ready);
  const provenance = {
    siftivra_binary_sha256: await fileSha(config.siftivra_binary),
    latestnews_main_sha256: await fileSha(path.join(config.latestnews_build, 'out/main/main.cjs')),
    latestnews_lock_sha256: await fileSha(path.join(config.latestnews_build, 'pnpm-lock.yaml')),
    siftivra_lock_sha256: await fileSha(path.join(toolsDir, '../../apps/desktop/Cargo.lock')),
    node_version: process.version,
  };
  requireCondition(provenance.siftivra_lock_sha256 === config.apps.siftivra.lock_sha256,
    'Siftivra lock differs from configured candidate');
  requireCondition(provenance.latestnews_lock_sha256 === config.apps.latestnews.lock_sha256,
    'LatestNews lock differs from configured candidate');
  const buildManifestPath = path.join(config.latestnews_build, 'native-normal-manifest.json');
  const buildManifest = JSON.parse(await readFile(buildManifestPath, 'utf8'));
  requireCondition(buildManifest.upstream_commit === config.apps.latestnews.commit
    && buildManifest.output_sha256?.['out/main/main.cjs'] === provenance.latestnews_main_sha256,
  'LatestNews build differs from its pinned manifest');
  provenance.latestnews_build_manifest_sha256 = await fileSha(buildManifestPath);
  requireCondition(provenance.siftivra_binary_sha256 === config.apps.siftivra.binary_sha256,
    'Siftivra binary differs from configured candidate');
  if (config.display_evidence) {
    const raw = await readFile(config.display_evidence);
    provenance.display_evidence = { path: config.display_evidence, sha256: sha(raw), observation: JSON.parse(raw) };
  }
  const { openFeedWindow } = await import('./native_feed_window.mjs');
  let signal = null;
  const onInterrupt = () => { signal ??= 'SIGINT'; };
  const onTerminate = () => { signal ??= 'SIGTERM'; };
  process.on('SIGINT', onInterrupt);
  process.on('SIGTERM', onTerminate);
  let result;
  try {
    result = await collectPairs(config, ready, { openFeedWindow, provenance, stopRequested: () => signal });
  } finally {
    process.off('SIGINT', onInterrupt);
    process.off('SIGTERM', onTerminate);
  }
  console.log(JSON.stringify({ status: result.status, pairs: result.pairs.length, s3_acceptance: result.s3_acceptance }));
  if (result.status !== 'collected') process.exitCode = 1;
}

if (process.argv[1] && pathToFileURL(path.resolve(process.argv[1])).href === import.meta.url) {
  main().catch(error => { console.error(error.message); process.exitCode = 1; });
}
