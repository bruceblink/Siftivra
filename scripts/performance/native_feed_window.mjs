// Native window adapters for the isolated S3 Feed comparison. Readiness is
// application state and window geometry, not a display presentation timestamp.
import { spawn } from 'node:child_process';
import { mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { createConnection } from 'node:net';
import { join } from 'node:path';
import { setTimeout as delay } from 'node:timers/promises';

const firstTitle = 'Synthetic article 000001';

function requestSocket(path, method, timeoutMs, params) {
    return new Promise((resolve, reject) => {
        const socket = createConnection(path);
        socket.setEncoding('utf8');
        let response = '';
        socket.setTimeout(timeoutMs, () => socket.destroy(new Error('Inspector timed out')));
        socket.on('error', reject);
        socket.on('connect', () => socket.write(`${JSON.stringify({ jsonrpc: '2.0', id: 1, method, params })}\n`));
        socket.on('data', (chunk) => {
            response += chunk;
            if (response.length > 4 * 1024 * 1024) return socket.destroy(new Error('Inspector reply exceeds limit'));
            if (!response.includes('\n')) return;
            socket.destroy();
            try {
                const reply = JSON.parse(response.split('\n', 1)[0]);
                if (reply.error) throw new Error('Inspector rejected request');
                resolve(reply.result);
            } catch (error) {
                reject(error);
            }
        });
        socket.on('end', () => reject(new Error('Inspector closed before replying')));
    });
}

function flatten(node, result = []) {
    if (!node || typeof node !== 'object') return result;
    result.push(node);
    for (const child of node.children ?? []) flatten(child, result);
    return result;
}

function intersectsViewport(bounds, viewport) {
    if (!Array.isArray(bounds) || bounds.length !== 4 || !bounds.every(Number.isFinite)
        || !Array.isArray(viewport) || viewport.length < 2 || !viewport.slice(0, 2).every(Number.isFinite)) return false;
    const [x, y, width, height] = bounds;
    const [viewportWidth, viewportHeight] = viewport;
    return width > 0 && height > 0 && viewportWidth > 0 && viewportHeight > 0
        && x < viewportWidth && y < viewportHeight && x + width > 0 && y + height > 0;
}

export function siftivraReady(reply) {
    const tree = reply?.tree;
    if (!tree) return null;
    const nodes = flatten(tree.accessibility);
    const status = nodes.find((node) => /^(\d+) visible · Remote service refreshed\./.test(node.value ?? node.name ?? ''));
    const count = status && Number((status.value ?? status.name).match(/^(\d+) visible/)[1]);
    const first = nodes.find((node) => node.role === 'article' && node.key === 'item-source-01-item-000001');
    if (count !== 120 || !first || !first.name?.includes(firstTitle) || first.hidden
        || first.states?.includes('hidden') || first.states?.includes('offscreen')
        || !intersectsViewport(first.bounds, tree.viewport)) return null;
    const themeToggle = nodes.find((node) => node.key === 'theme-toggle');
    const theme = themeToggle?.name === 'Switch to light theme' ? 'dark'
        : themeToggle?.name === 'Switch to dark theme' ? 'light' : null;
    return {
        width: tree.viewport?.[0] ?? null,
        height: tree.viewport?.[1] ?? null,
        scale: tree.scale ?? null,
        theme,
        item_count: count,
        first_title: firstTitle,
        first_article_bounds: first.bounds,
    };
}

export function parseFeedCount(label) {
    const match = /^(?:(\d+)\/)?(\d+) 条内容$/.exec(label ?? '');
    if (!match) return null;
    const total = Number(match[2]);
    const visible = match[1] === undefined ? null : Number(match[1]);
    if (!Number.isSafeInteger(total) || (visible !== null && (!Number.isSafeInteger(visible) || visible > total))) return null;
    return { total, visible };
}

function remainingTime(deadline) {
    const remaining = deadline - Date.now();
    if (remaining <= 0) throw new Error('Feed window deadline reached');
    return remaining;
}

async function beforeDeadline(operation, deadline) {
    return Promise.race([
        operation,
        delay(remainingTime(deadline), undefined, { ref: false }).then(() => {
            throw new Error('Feed window deadline reached');
        }),
    ]);
}

async function waitFor(check, deadline, stopped = () => false) {
    let lastError;
    while (Date.now() < deadline) {
        if (stopped()) throw new Error('Window process exited', { cause: lastError });
        try {
            const result = await check(Math.max(1, deadline - Date.now()));
            if (result) return result;
        } catch (error) {
            lastError = error;
        }
        await delay(Math.min(100, Math.max(0, deadline - Date.now())));
    }
    throw new Error('Feed window did not become ready before the deadline', { cause: lastError });
}

function waitForExit(child, timeoutMs) {
    if (child.exitCode !== null || child.signalCode !== null) return Promise.resolve();
    return new Promise((resolve, reject) => {
        const timer = setTimeout(() => {
            child.off('exit', onExit);
            reject(new Error('Window process did not exit'));
        }, timeoutMs);
        function onExit() {
            clearTimeout(timer);
            resolve();
        }
        child.once('exit', onExit);
    });
}

async function openSiftivra(settings, profile, deadline) {
    const socketDir = await mkdtemp('/tmp/sf-');
    const socketPath = join(socketDir, 'i.sock');
    const home = join(profile, 'home');
    const tmp = join(profile, 'tmp');
    const reading = join(profile, 'reading');
    let child;
    async function close() {
        let graceful = false;
        if (child?.pid && child.exitCode === null && child.signalCode === null) {
            try {
                const result = await requestSocket(socketPath, 'quit', 1500, { confirm: true });
                if (result?.quitting !== true) throw new Error('Inspector did not confirm quit');
                await waitForExit(child, 3000);
                graceful = true;
            } catch {
                child.kill('SIGTERM');
                try {
                    await waitForExit(child, 2000);
                } catch {
                    child.kill('SIGKILL');
                    await waitForExit(child, 2000);
                }
            }
        }
        await rm(socketDir, { recursive: true, force: true });
        return { graceful, exit_code: child?.exitCode ?? null, signal: child?.signalCode ?? null };
    }
    try {
        await Promise.all([home, tmp, reading].map((path) => mkdir(path, { recursive: true })));
        child = spawn(settings.siftivra_binary, [
            '--scene', settings.theme === 'light' ? 'remote-light' : 'remote',
            '--size', `${settings.width}x${settings.height}`, '--inspect-socket', socketPath,
        ], {
            env: {
                PATH: '/usr/bin:/bin:/usr/sbin:/sbin', HOME: home, CFFIXED_USER_HOME: home,
                TMPDIR: tmp, SIFTIVRA_READING_PROFILE_DIR: reading,
                SIFTIVRA_REMOTE_BASE_URL: `http://127.0.0.1:${settings.port}`,
            },
            stdio: 'ignore',
        });
        let spawnError;
        child.on('error', (error) => { spawnError = error; });
        const ready = await waitFor(async (remaining) => {
            const tree = await requestSocket(socketPath, 'tree', Math.min(remaining, 1000));
            return siftivraReady(tree);
        }, deadline, () => spawnError || child.exitCode !== null || child.signalCode !== null);
        return { pid: child.pid, ready, close };
    } catch (error) {
        await close();
        throw error;
    }
}

async function openLatestNews(settings, profile, deadline) {
    const require = createRequire(join(settings.latestnews_build, 'package.json'));
    const { _electron } = require('@playwright/test');
    const home = join(profile, 'home');
    const data = join(profile, 'data');
    const tmp = join(profile, 'tmp');
    await Promise.all([home, data, tmp].map((path) => mkdir(path, { recursive: true })));
    const configPath = join(data, 'news-api-config.json');
    const expected = { url: `http://localhost:${settings.port}`, mode: 'remote' };
    try {
        const existing = JSON.parse(await readFile(configPath, 'utf8'));
        if (existing.url !== expected.url || existing.mode !== expected.mode) throw new Error('Profile endpoint differs');
    } catch (error) {
        if (error.code !== 'ENOENT') throw error;
        await writeFile(configPath, JSON.stringify(expected), { flag: 'wx' });
    }
    const proxy = settings.proxy_url;
    const executablePath = join(settings.latestnews_build, 'node_modules/electron/dist/Electron.app/Contents/MacOS/Electron');
    let electron;
    async function close() {
        if (!electron) return { graceful: false, exit_code: null, signal: null };
        const process = electron.process();
        let graceful = false;
        try {
            await Promise.race([
                electron.close().then(() => { graceful = true; }),
                delay(3000, undefined, { ref: false }).then(() => { throw new Error('Electron close timed out'); }),
            ]);
        } catch {
            process.kill('SIGTERM');
            try {
                await waitForExit(process, 2000);
            } catch {
                process.kill('SIGKILL');
                await waitForExit(process, 2000);
            }
        }
        return { graceful, exit_code: process.exitCode, signal: process.signalCode };
    }
    try {
        electron = await _electron.launch({
            executablePath, timeout: remainingTime(deadline),
            args: [join(settings.latestnews_build, 'out'), `--user-data-dir=${data}`,
                `--proxy-server=${proxy}`, '--proxy-bypass-list=<-loopback>',
                '--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE localhost, EXCLUDE 127.0.0.1'],
            env: {
                PATH: '/usr/bin:/bin:/usr/sbin:/sbin', HOME: home, CFFIXED_USER_HOME: home, TMPDIR: tmp,
                LATESTNEWS_ELECTRON_LIFECYCLE_USER_DATA: data, NODE_USE_ENV_PROXY: '1',
                HTTP_PROXY: proxy, HTTPS_PROXY: proxy, ALL_PROXY: proxy, NO_PROXY: '',
            },
        });
        const page = await electron.firstWindow({ timeout: remainingTime(deadline) });
        await page.waitForURL('**/feed?scope=focus&since=all', { timeout: remainingTime(deadline) });
        const ready = await waitFor(async () => {
            const state = await beforeDeadline(page.evaluate(() => {
                const titleElement = document.querySelector('.feed-article-title');
                const title = titleElement?.textContent?.trim() ?? null;
                const rect = titleElement?.getBoundingClientRect();
                const style = titleElement && getComputedStyle(titleElement);
                const visible = Boolean(rect && rect.width > 0 && rect.height > 0
                    && rect.bottom > 0 && rect.right > 0 && rect.top < innerHeight && rect.left < innerWidth
                    && style?.visibility !== 'hidden' && style?.display !== 'none');
                const countLabel = [...document.querySelectorAll('.feed-toolbar *')]
                    .map((element) => element.children.length ? '' : element.textContent?.trim() ?? '')
                    .find((text) => /^(?:\d+\/)?\d+ 条内容$/.test(text)) ?? null;
                return {
                    width: window.innerWidth, height: window.innerHeight, scale: window.devicePixelRatio,
                    theme: document.documentElement.classList.contains('dark') ? 'dark' : 'light',
                    count_label: countLabel, first_title: title, first_visible: visible,
                };
            }), deadline);
            const count = parseFeedCount(state.count_label);
            if (count?.total !== 120 || state.first_title !== firstTitle || !state.first_visible) return null;
            return { width: state.width, height: state.height, scale: state.scale, theme: state.theme,
                item_count: count.total, initial_visible_count: count.visible, first_title: state.first_title };
        }, deadline, () => page.isClosed());
        return { pid: electron.process().pid, ready, close };
    } catch (error) {
        await close();
        throw error;
    }
}

export async function openFeedWindow(app, settings, profileDirectory, timeoutMs) {
    const deadline = Date.now() + timeoutMs;
    if (app === 'siftivra') return openSiftivra(settings, profileDirectory, deadline);
    if (app === 'latestnews') return openLatestNews(settings, profileDirectory, deadline);
    throw new Error('Unknown application');
}
