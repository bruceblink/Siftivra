import assert from 'node:assert/strict';
import test from 'node:test';
import { openFeedWindow, parseFeedCount, siftivraReady } from './native_feed_window.mjs';

function tree(count = 120) {
    return { tree: { viewport: [1280, 850], scale: 2, accessibility: {
        children: [
            { role: 'label', name: `${count} visible · Remote service refreshed.` },
            { key: 'theme-toggle', name: 'Switch to light theme' },
            { role: 'article', key: 'item-source-01-item-000001', name: 'Article Synthetic article 000001',
                bounds: [233.6, 378.1, 432.8, 104] },
        ],
    } } };
}

test('native readiness requires the complete remote feed and the first article', () => {
    assert.deepEqual(siftivraReady(tree()), {
        width: 1280, height: 850, scale: 2, theme: 'dark',
        item_count: 120, first_title: 'Synthetic article 000001', first_article_bounds: [233.6, 378.1, 432.8, 104],
    });
    assert.equal(siftivraReady(tree(4)), null);
    const missing = tree();
    missing.tree.accessibility.children.pop();
    assert.equal(siftivraReady(missing), null);
});

test('first article must have positive bounds inside the viewport', () => {
    for (const bounds of [[1280, 0, 100, 50], [0, 850, 100, 50], [0, 0, 0, 50], null]) {
        const sample = tree();
        sample.tree.accessibility.children[2].bounds = bounds;
        assert.equal(siftivraReady(sample), null);
    }
    const sample = tree();
    sample.tree.viewport = [0, 850];
    assert.equal(siftivraReady(sample), null);
    const hidden = tree();
    hidden.tree.accessibility.children[2].states = ['hidden'];
    assert.equal(siftivraReady(hidden), null);
});

test('unknown theme remains unknown and unsupported apps fail', async () => {
    const unknown = tree();
    unknown.tree.accessibility.children[1].name = 'Unknown';
    assert.equal(siftivraReady(unknown).theme, null);
    await assert.rejects(openFeedWindow('unknown', {}, '/tmp', 1), /Unknown application/);
});

test('LatestNews toolbar reports total and optionally displayed articles', () => {
    assert.deepEqual(parseFeedCount('40/120 条内容'), { total: 120, visible: 40 });
    assert.deepEqual(parseFeedCount('120 条内容'), { total: 120, visible: null });
    assert.equal(parseFeedCount('121/120 条内容'), null);
    assert.equal(parseFeedCount('部分来源未返回'), null);
});
