import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const [tree, seed = '1', randomCount = '2000'] = process.argv.slice(2);
const read = path => readFileSync(join(tree, path), 'utf8').split(/\r?\n/);
const source = read('src/renderer/browser-bridge.ts');
const shared = read('src/remote/shared.ts');
const executable = lines => lines.filter(line =>
  line.trim() && !/^\s*(?:\/\/|\/\*|\*)/.test(line));
const pinned = [
  [14, 21, [
    "const PREFIX = 'host:';",
    "export const hostTabId = (id: string): string => PREFIX + id;",
    "export const isHostTabId = (id: string): boolean => id.startsWith(PREFIX);",
    "const strip = (id: string): string => id.slice(PREFIX.length);",
    "const mark = (tab: PreviewTab): PreviewTab => ({ ...tab, id: PREFIX + tab.id });",
    "const markLogin = (state: PreviewLoginState): PreviewLoginState => ({ ...state, tabId: PREFIX + state.tabId });",
  ]],
  [29, 34, [
    "const hostOn = (): boolean => !participantMode() && hostSupports('remote-browser');",
    "const hostMark = (name: string): boolean => hostOn() && hostSupports(name);",
    "export const hostOps = (host: boolean): boolean => !host || hostMark(GUEST_FEATURE_REMOTE_BROWSER_PAGE);",
    "export const hostTabOps = (tabId: string): boolean => hostOps(isHostTabId(tabId));",
  ]],
  [38, 58, [
    "let sideTab = false;",
    "let sideHold = false;",
    "const sideListeners = new Set<(host: boolean) => void>();",
    "export const librarySideHost = (): boolean => mixedBridge() && (sideTab || sideHold);",
    "export const tabSideHost = (): boolean => mixedBridge() && sideTab;",
    "function moveSide(change: () => void): boolean {",
    "  if (!mixedBridge()) return false;",
    "  const before = librarySideHost();",
    "  const beforeTab = tabSideHost();",
    "  change();",
    "  const after = librarySideHost();",
    "  const afterTab = tabSideHost();",
    "  if (beforeTab !== afterTab) for (const listener of [...sideListeners]) listener(afterTab);",
    "  return before !== after;",
    "}",
  ]],
  [61, 61, [
    "export function setLibrarySide(host: boolean): boolean { return moveSide(() => { sideTab = host; }); }",
  ]],
  [64, 64, [
    "export function holdHostLibrary(on: boolean): boolean { return moveSide(() => { sideHold = on; }); }",
  ]],
  [318, 320, [
    "export function mixedBridge(): boolean {",
    "  return window.lair.remote.mode !== 'local' && Boolean(window.lair.browser) && !window.lair.browser?.relay;",
    "}",
  ]],
  [333, 338, [
    "export function tabAttachBridge(): PreviewBrowserBridge | undefined {",
    "  const own = window.lair.browser;",
    "  if (!own || !own.attachTab || !own.attachCheck) return undefined;",
    "  if (mixedBridge()) return hostMark(GUEST_FEATURE_REMOTE_BROWSER_COPY) ? previewBridge() : undefined;",
    "  return own.relay || window.lair.remote.mode === 'local' ? own : undefined;",
    "}",
  ]],
  [341, 343, [
    "export function sourceTabId(tabId: string): string {",
    "  return mixedBridge() && isHostTabId(tabId) ? strip(tabId) : tabId;",
    "}",
  ]],
  [346, 351, [
    "export function relayFor(tabId: string): RemoteBrowserRelay | undefined {",
    "  const web = window.lair.browser?.relay;",
    "  if (web) return web;",
    "  if (!mixedBridge() || !isHostTabId(tabId)) return undefined;",
    "  return (previewBridge() as Mixed).hostRelay;",
    "}",
  ]],
  [357, 362, [
    "export function clearBrowserData(projectKey: string, tabId?: string, expected?: BrowserStorageMode): Promise<boolean> {",
    "  const bridge = previewBridge()!;",
    "  if (mixedBridge() && (tabId ? isHostTabId(tabId) : librarySideHost())) return (bridge as Mixed).clearDataOnHost(projectKey, expected);",
    "  return bridge.clearData(projectKey, expected);",
    "}",
  ]],
];

const ts = pinned.flatMap(([first, last, expected]) => {
  const actual = executable(source.slice(first - 1, last));
  assert.deepEqual(actual, expected, `browser-bridge.ts lines ${first}–${last}`);
  return actual;
}).join('\n');

const features = ['PAGE', 'COPY'].map(suffix => {
  const name = `GUEST_FEATURE_REMOTE_BROWSER_${suffix}`;
  const expected = `export const ${name} = 'remote-browser-${suffix.toLowerCase()}';`;
  assert.deepEqual(shared.filter(line => line.startsWith(`export const ${name} `)), [expected]);
  return expected.replace('export ', '');
});

const js = ts.replace(/^export /gm, '')
  .replace(/: (?:string|boolean|PreviewTab|PreviewLoginState|PreviewBrowserBridge \| undefined|RemoteBrowserRelay \| undefined|Promise<boolean>)(?=[), =\n])/g, '')
  .replace('new Set<(host) => void>()', 'new Set()')
  .replace('change: () => void', 'change')
  .replace('tabId?, expected?: BrowserStorageMode', 'tabId, expected')
  .replace(/ as Mixed/g, '')
  .replace('previewBridge()!', 'previewBridge()');

const createOracle = new Function('window', 'participantMode', 'hostSupports', 'previewBridge',
  features.join('\n') + '\n' + js + `
return {
  hostTabId, isHostTabId, mark, markLogin, hostOn, hostMark, hostOps, hostTabOps,
  mixedBridge, librarySideHost, tabSideHost, tabAttachBridge, sourceTabId, relayFor, clearBrowserData,
  setLibrarySide, holdHostLibrary,
  setState(tab, hold) { sideTab = tab; sideHold = hold; },
  getState() { return [sideTab, sideHold]; },
  move(tab, hold) { return moveSide(() => { sideTab = tab; sideHold = hold; }); },
  listen(fn) { sideListeners.add(fn); },
};`);

const webRelay = {};
const hostRelay = {};
const mixedBridge = { hostRelay };
let clearCalls;
const clearData = host => (project, expected) => {
  clearCalls.push([host, project, expected]);
  return Promise.resolve(true);
};
mixedBridge.clearData = clearData(false);
mixedBridge.clearDataOnHost = clearData(true);

const window = { lair: { remote: {} } };
let participant, flags, own;
const oracle = createOracle(window, () => participant, name => flags.has(name),
  () => oracle.mixedBridge() ? mixedBridge : own);
const notifications = [];
oracle.listen(value => notifications.push(value));

function configure(modeLocal, hasBrowser, hasRelay, attachTab = false, attachCheck = false) {
  window.lair.remote.mode = modeLocal ? 'local' : 'guest';
  own = hasBrowser ? {
    relay: hasRelay ? webRelay : undefined,
    attachTab: attachTab ? () => {} : undefined,
    attachCheck: attachCheck ? () => {} : undefined,
    clearData: clearData(false),
  } : undefined;
  Object.defineProperty(window.lair, 'browser', { configurable: true, writable: true, value: own });
}
function supports(isParticipant, remote, page, copy) {
  participant = isParticipant;
  flags = new Set();
  if (remote) flags.add('remote-browser');
  if (page) flags.add('remote-browser-page');
  if (copy) flags.add('remote-browser-copy');
}

const cases = [];
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';
const encode = value => typeof value === 'string' ? hex(value) : String(Number(value));
function add(op, args, result) {
  cases.push({ input: [op, ...args.map(encode)].join(' '),
    expected: Array.isArray(result) ? result.map(encode).join(',') : encode(result) });
}

function ids(id) {
  add('host_tab_id', [id], oracle.hostTabId(id));
  add('mark', [id], oracle.mark({ id }).id);
  add('mark_login', [id], oracle.markLogin({ tabId: id }).tabId);
  add('is_host_tab_id', [id], oracle.isHostTabId(id));
}
function ops(host, id, p, remote, page) {
  supports(p, remote, page, false);
  add('host_ops', [host, p, remote, page], oracle.hostOps(host));
  add('host_tab_ops', [id, p, remote, page], oracle.hostTabOps(id));
}
function side(mixed, tab, hold) {
  configure(!mixed, true, false);
  oracle.setState(tab, hold);
  add('library_side_host', [mixed, tab, hold], oracle.librarySideHost());
  add('tab_side_host', [mixed, tab], oracle.tabSideHost());
}
function move(op, mixed, oldTab, oldHold, newTab, newHold, change) {
  configure(!mixed, true, false);
  oracle.setState(oldTab, oldHold);
  notifications.length = 0;
  const library = change();
  const tab = notifications.length !== 0;
  assert.deepEqual(notifications, tab ? [newTab] : []);
  assert.deepEqual(oracle.getState(), mixed ? [newTab, newHold] : [oldTab, oldHold]);
  add(op, [mixed, oldTab, oldHold, newTab, newHold], [library, tab]);
}
function attach(browser, tab, check, local, relay, p, remote, copy) {
  configure(local, browser, relay, tab, check);
  supports(p, remote, false, copy);
  add('attach_code', [browser, tab, check, local, relay, p, remote, copy],
    [undefined, mixedBridge, own].indexOf(oracle.tabAttachBridge()));
}
function sourceId(mixed, id) {
  configure(!mixed, true, false);
  const result = oracle.sourceTabId(id);
  add('source_offset', [mixed, id], [Buffer.byteLength(id) - Buffer.byteLength(result), result]);
}
function relay(web, mixed, id) {
  configure(!mixed, true, web && !mixed);
  if (web && mixed) {
    // Exercise web priority with independent observations. A stable browser cannot be both.
    let first = true;
    Object.defineProperty(window.lair, 'browser', { configurable: true, get() {
      if (!first) return own;
      first = false;
      return { relay: webRelay };
    } });
  }
  add('relay_code', [web, mixed, id], [undefined, webRelay, hostRelay].indexOf(oracle.relayFor(id)));
}
function clear(mixed, id, tab, hold) {
  configure(!mixed, true, false);
  oracle.setState(tab, hold);
  clearCalls = [];
  oracle.clearBrowserData('project', id, 'expected');
  assert.equal(clearCalls.length, 1);
  assert.deepEqual(clearCalls[0].slice(1), ['project', 'expected']);
  add('clear_side', [mixed, id ?? '', tab, hold], clearCalls[0][0]);
}

function* grid(n) {
  for (let mask = 0; mask < 2 ** n; mask++) {
    yield Array.from({ length: n }, (_, i) => Boolean(mask & (1 << i)));
  }
}

const boundary = ['', 'h', 'host', 'host:', 'host:x', 'Host:x', ' host:', 'hos',
  '한글', 'host:🙂', 'host:host:x', 'host\0', 'host:\n', 'x'.repeat(4096), 'host:' + '한🙂'.repeat(1024)];
for (const args of grid(3)) {
  configure(...args);
  add('mixed_bridge', args, oracle.mixedBridge());
  side(...args);
}
for (const args of grid(8)) attach(...args);
for (const [mixed, a, b, c, d] of grid(5)) {
  move('move_side', mixed, a, b, c, d, () => oracle.move(c, d));
  if (b === d) move('set_library_side', mixed, a, b, c, d, () => oracle.setLibrarySide(c));
  if (a === c) move('hold_host_library', mixed, a, b, c, d, () => oracle.holdHostLibrary(d));
}
for (const id of boundary) {
  ids(id);
  for (const [host, p, remote, page] of grid(4)) ops(host, id, p, remote, page);
  for (const [web, mixed] of grid(2)) relay(web, mixed, id);
  for (const [mixed, tab, hold] of grid(3)) clear(mixed, id, tab, hold);
  for (const [mixed] of grid(1)) sourceId(mixed, id);
}
for (const [mixed, tab, hold] of grid(3)) clear(mixed, undefined, tab, hold);

let state = Number(seed) >>> 0;
function next(max) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % max;
}
const bit = () => Boolean(next(2));
const parts = ['a', ':', ' ', '\n', '\0', '한', '🙂', '𐐀', '\ue000'];
for (let i = 0; i < Number(randomCount); i++) {
  const id = (bit() ? 'host:' : '') +
    Array.from({ length: next(64) }, () => parts[next(parts.length)]).join('');
  const mixed = bit();
  const tab = bit();
  const hold = bit();
  const newTab = bit();
  const newHold = bit();
  ids(id);
  ops(bit(), id, bit(), bit(), bit());
  side(mixed, tab, hold);
  move('move_side', mixed, tab, hold, newTab, newHold, () => oracle.move(newTab, newHold));
  attach(...Array.from({ length: 8 }, bit));
  sourceId(mixed, id);
  relay(bit(), mixed, id);
  clear(mixed, id, tab, hold);
}
process.stdout.write(JSON.stringify(cases));
