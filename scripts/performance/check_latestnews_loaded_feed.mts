// Run the fixed upstream view against the shared synthetic loaded collections.
// Usage: node scripts/performance/check_latestnews_loaded_feed.mts /path/to/LatestNews /path/to/samples
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, symlinkSync } from "node:fs";
import { createRequire } from "node:module";
import { Socket } from "node:net";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

const revision = "de296df70c427be159539793e03f533a9208a96a";
const [upstreamArg, samplesArg, ...extra] = process.argv.slice(2);
if (!upstreamArg || !samplesArg || extra.length) {
    throw new Error("Usage: node check_latestnews_loaded_feed.mts /path/to/LatestNews /path/to/samples");
}
const upstream = resolve(upstreamArg);
const samples = resolve(samplesArg);

// Do not fetch missing Git objects or allow network access while loading the
// upstream modules. The source archive and installed dependencies are local.
process.env.GIT_NO_LAZY_FETCH = "1";
process.env.GIT_ALLOW_PROTOCOL = "file";
process.env.GIT_TERMINAL_PROMPT = "0";
process.env.TSX_DISABLE_CACHE = "1";
globalThis.fetch = async () => { throw new Error("Network access is disabled"); };
Socket.prototype.connect = function () { throw new Error("Network access is disabled"); };

const temporary = mkdtempSync(join(tmpdir(), "siftivra-latestnews-feed-"));
try {
    const archive = execFileSync("git", ["-C", upstream, "archive", revision, "shared", "package.json"], {
        maxBuffer: 64 * 1024 * 1024,
    });
    execFileSync("tar", ["-x", "-C", temporary], { input: archive });
    symlinkSync(join(upstream, "node_modules"), join(temporary, "node_modules"), "dir");
    const require = createRequire(join(temporary, "package.json"));
    const lock = execFileSync("git", ["-C", upstream, "show", `${revision}:pnpm-lock.yaml`], { encoding: "utf8" });
    for (const dependency of ["tsx", "zod"]) {
        const installed = require(`${dependency}/package.json`).version;
        const pinned = lock.match(new RegExp(`^      ${dependency}:\\n        specifier: [^\\n]+\\n        version: ([^\\n(]+)`, "m"))?.[1];
        assert.equal(installed, pinned, `${dependency} must match the fixed upstream lock`);
    }
    await import(pathToFileURL(require.resolve("tsx/esm")).href);
    const { createUnifiedFeedView, getUnifiedFeedVisibleItems } = await import(
        pathToFileURL(join(temporary, "shared/unified-feed.ts")).href
    );

    for (const count of [3000, 10000]) {
        const sample = JSON.parse(readFileSync(join(samples, `feed-${count}.json`), "utf8"));
        assert.equal(sample.version, 1);
        assert.equal(sample.sources.length, 30);
        assert.equal(sample.articles.length, count);
        const bySource = new Map(sample.sources.map(source => [source.id, {
            id: source.id, name: source.name, status: "success", updatedTime: sample.generated_at, items: [],
        }]));
        assert.equal(bySource.size, 30);
        for (const article of sample.articles) {
            const source = bySource.get(article.source_id);
            assert.ok(source, `Unknown source ${article.source_id}`);
            source.items.push({ id: article.id, title: article.title, url: article.url, pubDate: article.published_at });
        }
        // This is an already-loaded collection, not a wire response. The normal
        // route limits its view to 120 and the wire schema limits each source to 30.
        const responses = [...bySource.values()];
        const full = createUnifiedFeedView(responses);
        assert.equal(full.totalItemCount, count);
        assert.equal(full.filteredItemCount, count);
        assert.equal(full.items.length, count);
        assert.equal(full.sourceSummaries.length, 30);
        assert.equal(full.sourceSummaries.reduce((sum, entry) => sum + entry.itemCount, 0), count);
        for (let index = 0; index < count; index++) {
            const article = sample.articles[index];
            const item = full.items[index];
            assert.equal(item.url, article.url);
            assert.equal(item.sourceId, article.source_id);
            assert.deepEqual(item.sourceIds, [article.source_id]);
        }
        const normal = createUnifiedFeedView(responses, { limit: 120 });
        assert.equal(normal.totalItemCount, count);
        assert.equal(normal.filteredItemCount, count);
        assert.equal(normal.items.length, 120);
        assert.deepEqual(normal.items.map(item => item.url), sample.articles.slice(0, 120).map(article => article.url));
        assert.equal(getUnifiedFeedVisibleItems(normal.items, 40).length, 40);
        assert.equal(getUnifiedFeedVisibleItems(normal.items, 160).length, 120);
        console.log(JSON.stringify({ revision, count, sources: 30, ordered: true, sourceMapping: true,
            normalLimit: 120, initialVisible: 40,
            maxItemsPerSource: Math.max(...responses.map(source => source.items.length)) }));
    }
} finally {
    rmSync(temporary, { recursive: true, force: true });
}
