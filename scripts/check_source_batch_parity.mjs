// Compare our synthetic vectors with the pinned LatestNews validator.
// Usage: node scripts/check_source_batch_parity.mjs /path/to/LatestNews
import { execFileSync } from 'node:child_process';
import { createRequire } from 'node:module';
import { mkdtempSync, readFileSync, rmSync, symlinkSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const revision = 'de296df70c427be159539793e03f533a9208a96a';
if (!process.argv[2]) throw new Error('Provide the local LatestNews checkout');
const upstream = resolve(process.argv[2]);
const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const vectors = JSON.parse(readFileSync(join(root, 'crates/siftivra-contract/tests/source_batch_parity.json')));
const temporary = mkdtempSync(join(tmpdir(), 'siftivra-parity-'));

try {
    const archive = execFileSync('git', ['-C', upstream, 'archive', revision, 'shared', 'package.json'], {
        maxBuffer: 64 * 1024 * 1024,
    });
    execFileSync('tar', ['-x', '-C', temporary], { input: archive });
    symlinkSync(join(upstream, 'node_modules'), join(temporary, 'node_modules'), 'dir');
    const require = createRequire(join(temporary, 'package.json'));
    const lock = execFileSync('git', ['-C', upstream, 'show', `${revision}:pnpm-lock.yaml`], { encoding: 'utf8' });
    for (const dependency of ['tsx', 'zod']) {
        const installed = require(`${dependency}/package.json`).version;
        const pinned = lock.match(new RegExp(`^      ${dependency}:\\n        specifier: [^\\n]+\\n        version: ([^\\n]+)`, 'm'))?.[1];
        if (installed !== pinned) throw new Error(`${dependency}: installed ${installed}, lock ${pinned}`);
        console.log(`${dependency} ${installed} matches pinned lock`);
    }
    await import(pathToFileURL(require.resolve('tsx/esm')).href);
    const { validateSourceBatchResponse } = await import(pathToFileURL(join(temporary, 'shared/source-response-schema.ts')).href);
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
} finally {
    rmSync(temporary, { recursive: true, force: true });
}
