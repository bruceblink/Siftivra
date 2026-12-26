// Compare our synthetic vectors with the pinned LatestNews validator.
// Usage: node scripts/check_source_batch_parity.mjs /path/to/LatestNews [--selection-fixtures /path/to/output.json]
import { execFileSync } from 'node:child_process';
import { createRequire } from 'node:module';
import { mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const revision = 'de296df70c427be159539793e03f533a9208a96a';
if (!process.argv[2] || (process.argv.length !== 3 &&
    !(process.argv.length === 5 && process.argv[3] === '--selection-fixtures' && process.argv[4])))
    throw new Error('Usage: node scripts/check_source_batch_parity.mjs /path/to/LatestNews [--selection-fixtures /path/to/output.json]');
const upstream = resolve(process.argv[2]);
const fixturePath = process.argv[3] === '--selection-fixtures' && process.argv[4]
    ? resolve(process.argv[4])
    : undefined;
const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const vectors = JSON.parse(readFileSync(join(root, 'crates/siftivra-contract/tests/source_batch_parity.json')));
const temporary = mkdtempSync(join(tmpdir(), 'siftivra-parity-'));

try {
    const archive = execFileSync('git', ['-C', upstream, 'archive', revision, 'shared', 'server/utils',
        'crawler-platform', 'package.json', 'tsconfig.base.json'], {
        maxBuffer: 64 * 1024 * 1024,
    });
    execFileSync('tar', ['-x', '-C', temporary], { input: archive });
    symlinkSync(join(upstream, 'node_modules'), join(temporary, 'node_modules'), 'dir');
    // The pinned server utilities use the same TypeScript path aliases as the
    // upstream application. Only the isolated export is read by the loader.
    process.env.TSX_TSCONFIG_PATH = join(temporary, 'tsconfig.base.json');
    const require = createRequire(join(temporary, 'package.json'));
    const lock = execFileSync('git', ['-C', upstream, 'show', `${revision}:pnpm-lock.yaml`], { encoding: 'utf8' });
    for (const dependency of ['tsx', 'zod', 'h3']) {
        const installed = require(`${dependency}/package.json`).version;
        const pinned = lock.match(new RegExp(`^      ${dependency}:\\n        specifier: [^\\n]+\\n        version: ([^\\n(]+)`, 'm'))?.[1];
        if (installed !== pinned) throw new Error(`${dependency}: installed ${installed}, lock ${pinned}`);
        console.log(`${dependency} ${installed} matches pinned lock`);
    }
    await import(pathToFileURL(require.resolve('tsx/esm')).href);
    const { validateSourceBatchResponse } = await import(pathToFileURL(join(temporary, 'shared/source-response-schema.ts')).href);
    const { resolveSourceBatchSelection } = await import(pathToFileURL(join(temporary, 'shared/source-batch.ts')).href);
    const { createSourceBatchResponse } = await import(pathToFileURL(join(temporary, 'shared/source-batch-response.ts')).href);
    const { resolveEntireSourcesWithDiagnostics } = await import(pathToFileURL(join(temporary, 'server/utils/resolve-entire-sources.ts')).href);
    let failures = 0;
    for (const test of vectors.cases) {
        const response = structuredClone(vectors.response);
        for (const [path, value] of Object.entries(test.response ?? {})) {
            const parts = path.slice(1).split('/');
            const key = parts.pop();
            const parent = parts.reduce((current, part) => current[part], response);
            parent[key] = value;
        }
        for (const path of test.remove ?? []) {
            const parts = path.slice(1).split('/');
            const key = parts.pop();
            const parent = parts.reduce((current, part) => current[part], response);
            if (Array.isArray(parent)) parent.splice(Number(key), 1);
            else delete parent[key];
        }
        let valid = true;
        try {
            validateSourceBatchResponse(response, { ...vectors.request, ...test.request });
        } catch {
            valid = false;
        }
        if (valid !== test.valid) {
            console.error(`${test.name}: LatestNews=${valid}, expected=${test.valid}`);
            failures++;
        }
    }
    const differences = vectors.cases.filter(test => test.siftivraValid !== undefined && test.siftivraValid !== test.valid);
    for (const test of differences) console.log(`Documented difference ${test.name}: ${test.difference}`);
    console.log(`${vectors.cases.length - failures}/${vectors.cases.length} vectors matched LatestNews ${revision}`);
    console.log(`${vectors.cases.length - differences.length}/${vectors.cases.length} expected Siftivra outcomes match LatestNews`);
    if (failures) process.exitCode = 1;
    const selectionCases = await compareSelections({
        resolveSourceBatchSelection, createSourceBatchResponse, validateSourceBatchResponse,
        resolveEntireSourcesWithDiagnostics,
    });
    if (fixturePath) writeFileSync(fixturePath, JSON.stringify({ revision, cases: selectionCases }, null, 2) + '\n');
} finally {
    rmSync(temporary, { recursive: true, force: true });
}

// Synthetic source content is independent of the pinned source catalog.
// The upstream functions own selector expansion, filtering, and validation.
async function compareSelections({
    resolveSourceBatchSelection, createSourceBatchResponse, validateSourceBatchResponse,
    resolveEntireSourcesWithDiagnostics,
}) {
    const cases = [
        { name: 'explicit-and-alias', request: { sources: ['weibo', 'v2ex', 'v2ex-share'] } },
        { name: 'source-and-sources', request: { source: 'v2ex', sources: ['weibo', 'v2ex-share'] } },
        { name: 'unknown-and-disabled', request: { sources: ['weibo', 'missing-source', 'qqvideo'] } },
        { name: 'column-only', request: { column: 'tech', limit: 2 } },
        { name: 'type-only', request: { type: 'realtime', limit: 2 } },
        { name: 'mixed-selectors', request: { source: 'weibo', column: 'finance', type: 'hottest', limit: 2 } },
        { name: 'invalid-selectors', request: { sources: ['weibo'], column: 'unknown-column', type: 'unknown-type' } },
        { name: 'timezone-and-limit', request: { sources: ['weibo'], since: '2023-11-14T00:00:00+08:00', limit: 1 } },
        { name: 'empty-result', request: { sources: ['weibo'], since: 1_700_000_000_000, limit: 2 }, empty: true },
        { name: 'partial-source', request: { sources: ['weibo', 'v2ex'] }, failedSource: 'v2ex-share' },
        { name: 'pending-cache', request: { sources: ['weibo', 'v2ex'] }, pendingSource: 'v2ex-share' },
    ];
    const now = 1_700_000_000_000;
    const results = [];
    for (const { name, request, empty, failedSource, pendingSource } of cases) {
        const selection = resolveSourceBatchSelection(request);
        if (name === 'explicit-and-alias' && selection.sourceIds.join(',') !== 'weibo,v2ex-share')
            throw new Error('Explicit alias selection changed');
        if (name === 'source-and-sources' && selection.sourceIds.join(',') !== 'weibo,v2ex-share')
            throw new Error('Source and sources union changed');
        if (name === 'unknown-and-disabled' && selection.invalidSourceIds.join(',') !== 'missing-source,qqvideo')
            throw new Error('Invalid or disabled source handling changed');
        if (name === 'invalid-selectors' && selection.filterErrors.length !== 2)
            throw new Error('Invalid selector diagnostics changed');
        if (['column-only', 'type-only', 'mixed-selectors'].includes(name) && selection.sourceIds.length < 2)
            throw new Error(`${name}: expected remote catalog expansion`);
        if ((failedSource || pendingSource) && !selection.sourceIds.includes(failedSource ?? pendingSource))
            throw new Error(`${name}: expected selected source`);
        const items = id => empty ? [] : [
            { id: `${id}-new`, title: 'Synthetic new', url: 'https://example.test/new', pubDate: now + 1000 },
            { id: `${id}-old`, title: 'Synthetic old', url: 'https://example.test/old', pubDate: now - 1000 },
        ];
        // The actual server resolver receives only in-memory fetch and save
        // functions. A pending fetch is released after the response returns.
        let release;
        const gate = new Promise(resolve => { release = resolve; });
        const pending = [];
        const resolved = await resolveEntireSourcesWithDiagnostics({
            sourceIds: selection.sourceIds,
            invalidSourceIds: selection.invalidSourceIds,
            cacheEntries: pendingSource ? [{ id: 'weibo', items: items('weibo'), updated: now }] : [],
            now,
            batchTimeoutMs: 25,
            preferCached: Boolean(pendingSource),
            background: pendingSource ? promise => pending.push(promise) : undefined,
            fetchMissing: async id => {
                if (id === failedSource) throw { code: 'TIMEOUT' };
                if (id === pendingSource) await gate;
                return items(id);
            },
            saveCache: async () => {},
        });
        if (pendingSource && (!resolved.meta.partial || resolved.meta.omittedSourceIds.length !== 1 ||
            resolved.meta.omittedSourceIds[0] !== pendingSource || resolved.errors.length !== 0 || pending.length === 0))
            throw new Error('Pending cached source must be omitted without a source error');
        if (failedSource && (!resolved.meta.partial || !resolved.errors.some(error =>
            error.sourceId === failedSource && error.code === 'TIMEOUT')))
            throw new Error('Failed source must have a timeout diagnostic');
        release();
        await Promise.all(pending);
        const response = createSourceBatchResponse({
            ...resolved,
            meta: {
                ...resolved.meta,
                partial: resolved.meta.partial || selection.filterErrors.length > 0,
            },
            errors: [...resolved.errors, ...selection.filterErrors],
        }, request, selection.sourceIds);
        // Every response here should be accepted by the pinned upstream validator.
        validateSourceBatchResponse(response, request);
        results.push({ name, request, selection, response, valid: true });
    }
    const base = results.find(result => result.name === 'timezone-and-limit');
    const mixed = results.find(result => result.name === 'mixed-selectors');
    const explicit = results.find(result => result.name === 'explicit-and-alias');
    const negatives = [
        ['wrong-time-echo', base, response => { response.meta.filters.since += 1; }],
        ['wrong-limit-echo', base, response => { response.meta.filters.limit = 2; }],
        ['wrong-column-echo', mixed, response => { response.meta.filters.columns = ['other']; }],
        ['wrong-type-echo', mixed, response => { response.meta.filters.types = ['normal']; }],
        ['wrong-source-echo', base, response => {
            response.data[0].id = 'other';
            response.meta.filters.sourceIds = ['other'];
        }],
        ['missing-partition', base, response => { response.meta.omittedSourceIds = ['missing-source']; }],
        ['silent-explicit-omission', explicit, response => {
            response.data.pop();
            response.meta.filters.sourceIds.pop();
            response.meta.resolvedSourceCount = response.data.length;
            response.meta.itemCount = response.data.reduce((count, source) => count + source.items.length, 0);
            response.meta.unfilteredItemCount = response.meta.itemCount;
            response.meta.partial = true;
            response.errors = [{ message: 'Synthetic generic error' }];
        }],
        ['unrelated-source-error', base, response => {
            response.meta.partial = true;
            response.errors = [{ sourceId: 'other', message: 'Synthetic error' }];
        }],
    ];
    for (const [name, original, mutate] of negatives) {
        const response = structuredClone(original.response);
        mutate(response);
        let valid = true;
        try { validateSourceBatchResponse(response, original.request); } catch { valid = false; }
        if (valid) throw new Error(`${name}: upstream unexpectedly accepted invalid response`);
        results.push({ name, request: original.request, selection: original.selection, response, valid });
    }
    console.log(`${cases.length} accepted and ${negatives.length} rejected pinned selector/response cases passed`);
    return results;
}
