// LMAP-FG output judge. Usage: node judge.mjs <lair copy dir> <cases.json> [--print-cuts]
// Runs the exact Lair lines at fc7754176 (LMAP-O form: run.py checks every cut piece is a run of lines of the copy) with
// the types stripped: route-guide.ts l36-50 (serve port, args, commands) and from src/remote/tailscale-serve.ts the
// limits + SUGGEST_PORTS (l15-21), isApprovalUrl, target, addressOf, baseState, sameTarget, parseJson, reason, the owned
// mark read / write / remove, usesPort, usedPorts, firstFreePort, inspect, readState, exclusive, deniedHint, serveOn and
// serveOff. Host fakes (not Lair lines): `run` answers from the case's scripted results (the approval URL is the first
// scripted URL that passes the loaded isApprovalUrl, as `run` does with `watch`), `tailscaleBinary` from a scripted list,
// `t(key, params)` gives `key|k=v…`, the fs calls work on one in-memory mark file.
// Loads: lair (the lines as they are), spec (every KD swap), and K1..K4 (one KD swap each, to tag a difference):
//  KD-1 `.trim()` is ASCII trim (9-13, 32); KD-2 `reason` drops a lone high surrogate left at the 200-unit cut;
//  KD-3 `Number(` is the strict port parse (ASCII trim, empty 0, optional `+`, digits only); KD-4 `new URL` is the byte
//  rule of is_approval_url.
// Per case it prints `<spec answer>\t<lair answer>\t<KD tag or ->\t<harness line>`. The ports must equal spec.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [lair, casesPath] = process.argv.slice(2);
function read(path, sha256) {
  const blob = readFileSync(join(lair, path));
  assert.equal(createHash('sha256').update(blob).digest('hex'), sha256, path);
  return blob.toString('utf8');
}
const guide = read('src/remote/route-guide.ts', '91a56303c49983462e1664e205c8bdded941ca59e4f19001a1e26db7443f06c7');
const serve = read('src/remote/tailscale-serve.ts', 'da89828cb60795cf23ab27de8104809278dd6311288fb3f5cf1ae3a38dc50b7a');
const shared = read('src/remote/shared.ts', '38828edb789f30db3c43d8a27c29c9b478de7e6542a461f3f3010d55cb814447');
const canvasPort = shared.split('\n')[1225];
assert.equal(canvasPort, 'export const TAILSCALE_CANVAS_SERVE_PORT = 8448;');

function cut(text, re, what) {
  const m = text.match(re);
  if (!m) throw new Error(`judge: cannot find ${what}`);
  return m[0];
}
const block = (text, start, what) => cut(text, new RegExp(`^${start}[^]*?^\\}$`, 'm'), what);
const line = (text, start, what) => cut(text, new RegExp(`^${start}.*$`, 'm'), what);
const run = (text, start, end, what) => cut(text, new RegExp(`^${start}[^]*?^${end}.*$`, 'm'), what);

const pieces = [
  run(guide, 'export const DEFAULT_TAILSCALE_SERVE_PORT = ', 'export function tailscaleServeOffCommand\\(', 'route-guide l36-50'),
  run(serve, 'const READ_LIMIT_MS = ', 'const SUGGEST_PORTS = ', 'limits + SUGGEST_PORTS'),
  block(serve, 'export function isApprovalUrl\\(', 'isApprovalUrl'),
  line(serve, 'function target\\(', 'target'),
  block(serve, 'function addressOf\\(', 'addressOf'),
  block(serve, 'function baseState\\(', 'baseState'),
  block(serve, 'function sameTarget\\(', 'sameTarget'),
  block(serve, 'function parseJson\\(', 'parseJson'),
  line(serve, 'function reason\\(', 'reason'),
  block(serve, 'export async function readOwnedMark\\(', 'readOwnedMark'),
  block(serve, 'async function writeOwnedMark\\(', 'writeOwnedMark'),
  block(serve, 'async function removeOwnedMark\\(', 'removeOwnedMark'),
  block(serve, 'function usesPort\\(', 'usesPort'),
  block(serve, 'function usedPorts\\(', 'usedPorts'),
  block(serve, 'function firstFreePort\\(', 'firstFreePort'),
  block(serve, 'async function inspect\\(', 'inspect'),
  block(serve, 'export async function readState\\(', 'readState'),
  line(serve, 'let inflight', 'inflight'),
  block(serve, 'function exclusive\\(', 'exclusive'),
  line(serve, 'function deniedHint\\(', 'deniedHint'),
  block(serve, 'export function serveOn\\(', 'serveOn'),
  block(serve, 'export function serveOff\\(', 'serveOff'),
  block(serve, 'async function openCanvas\\(', 'openCanvas'),
  block(serve, 'async function closeCanvas\\(', 'closeCanvas'),
  canvasPort,
];
if (process.argv[4] === '--print-cuts') {
  process.stdout.write(JSON.stringify(pieces));
  process.exit(0);
}

// Host glue (not Lair lines): the imports of tailscale-serve.ts as fakes over a per-case host object.
const glue = [
  'let H; export function setHost(h) { H = h; }',
  'const t = (key, params) => H.t(key, params);',
  'const tailscaleBinary = () => H.binary();',
  'const readFile = async p => H.readFile(p);',
  'const writeFile = async (p, d) => H.writeFile(p, d);',
  'const rename = async (a, b) => H.rename(a, b);',
  'const rm = async p => H.rm(p);',
  "const randomUUID = () => 'u';",
  'function run(file, args, limitMs, watch) { return H.run(file, args, limitMs, watch); }',
  'function inspect(port, options) { H.select(options.viewPort); return inspectImpl(port, options); }',
].join('\n');
const source = [glue, ...pieces, 'export { sameTarget, reason, firstFreePort, parseJson };'].join('\n');

/* eslint-disable no-extend-native */
const asciiSpace = c => c === 32 || (c >= 9 && c <= 13);
String.prototype.asciiTrim = function () {
  let lo = 0, hi = this.length;
  while (lo < hi && asciiSpace(this.charCodeAt(lo))) lo++;
  while (hi > lo && asciiSpace(this.charCodeAt(hi - 1))) hi--;
  return this.slice(lo, hi);
};
String.prototype.dropHalf = function () {
  const last = this.charCodeAt(this.length - 1);
  return last >= 0xd800 && last <= 0xdbff ? this.slice(0, -1) : String(this);
};
/* eslint-enable no-extend-native */
globalThis.strictNumber = s => {
  const v = s.asciiTrim();
  if (v === '') return 0;
  return /^\+?[0-9]+$/.test(v) ? Number(v.replace('+', '')) : NaN;
};
globalThis.specApproval = value => {
  let lo = 0, hi = value.length;
  while (lo < hi && value.charCodeAt(lo) <= 32) lo++;
  while (hi > lo && value.charCodeAt(hi - 1) <= 32) hi--;
  const pre = 'https://login.tailscale.com';
  if (hi - lo < pre.length || value.slice(lo, lo + pre.length).replace(/[A-Z]/g, c => c.toLowerCase()) !== pre) return false;
  const rest = value.slice(lo + pre.length, hi);
  const m = rest.match(/^(?::([0-9]*))?(?:[/?#\\]|$)/);
  return !!m && (m[1] === undefined || m[1] === '' || Number(m[1]) <= 65535);
};

const swap = (src, from, to, n) => {
  if (src.split(from).length !== n + 1) throw new Error(`judge: expected ${n} of ${from}`);
  return src.replaceAll(from, to);
};
// Rename the exact inspect declaration so the host can select the scripted status stream by its view.
const body = swap(source, 'async function inspect(', 'async function inspectImpl(', 1);
const KD = [
  s => swap(s, '.trim()', '.asciiTrim()', 4),
  s => swap(s, 'text.trim().slice(0, 200); }', 'text.trim().slice(0, 200).dropHalf(); }', 1),
  s => swap(swap(s, 'used.add(Number(key));', 'used.add(strictNumber(key));', 1),
    'Number(key.slice(', 'strictNumber(key.slice(', 1),
  s => swap(s, "const url = new URL(value);\n    return url.protocol === 'https:' && url.hostname === 'login.tailscale.com';",
    'return specApproval(value);', 1),
];
const load = src => import('data:text/javascript,' + encodeURIComponent(stripTypeScriptTypes(src)));
// spec: KD-2 before KD-1 (KD-2 matches the text as written)
const specBody = KD[0](KD[3](KD[2](KD[1](body))));
const L = await load(body);
const S = await load(specBody);
const K = await Promise.all(KD.map(f => load(f(body))));

// ---------------------------------------------------------------- host prep
const dec = v => (v === '__undefined' ? undefined : Array.isArray(v) ? v.map(dec)
  : v && typeof v === 'object' ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, dec(x)])) : v);
const hex = s => Buffer.from(s ?? '', 'utf8').toString('hex');
const x = v => 'x' + hex(typeof v === 'string' ? v : '');
const b = v => (v ? 1 : 0);
const list = (vs, f) => [vs.length, ...vs.map(f)].join(' ');
const PHASES = ['missing', 'error', 'needs-login', 'needs-machine-auth', 'stopped', 'conflict', 'on', 'ready', 'needs-approval',
  'denied'];
const BACKENDS = ['NeedsLogin', 'NeedsMachineAuth', 'Stopped', 'Running'];
const MARK = '/data/remote/tailscale-serve-owned.json';

function host(m, c) {
  const store = { file: c.markRaw, tmp: undefined };
  const work = { reads: c.reads, act: c.act, cursor: -1 };
  const canvas = c.canvas && { ...c.canvas, cursor: -1 };
  const writes = c.writes ?? [c.writeOk];
  const effects = [];
  let bin = 0, write = 0, view, selected;
  const res = v => ({ out: v.out ?? '', err: v.err ?? '', code: v.code === undefined ? 0 : v.code, timedOut: !!v.timedOut,
    approvalUrl: null });
  return {
    effects,
    select: port => { view = port; selected = canvas && canvas.port === port ? canvas : work; },
    t: (key, params) => key + (params ? Object.entries(params).map(([k, v]) => `|${k}=${v}`).join('') : ''),
    binary: () => (c.files[Math.min(bin++, c.files.length - 1)] ? '/usr/bin/tailscale' : null),
    readFile: async () => { if (store.file === undefined) throw new Error('ENOENT'); return store.file; },
    writeFile: async (p, d) => {
      const ok = writes[Math.min(write++, writes.length - 1)];
      effects.push(`W:${markProj(JSON.parse(d))}:${b(ok)}`);
      if (!ok) throw new Error('EACCES');
      store.tmp = d;
    },
    rename: async () => { store.file = store.tmp; store.tmp = undefined; },
    rm: async p => {
      effects.push(p === MARK ? 'D' : 'X');
      if (p === MARK) store.file = undefined;
      else store.tmp = undefined;
    },
    run: async (file, args, limit, watch) => {
      const command = args.map(hex).join(',');
      if (args[0] === 'status') {
        effects.push(`R:${view ?? '-'}:${command}`);
        selected.cursor = Math.min(selected.cursor + 1, selected.reads.length - 1);
        return res(selected.reads[selected.cursor].status);
      }
      if (args[0] === 'serve' && args[1] === 'status') {
        effects.push(`R:${view ?? '-'}:${command}`);
        return res(selected.reads[selected.cursor].serve);
      }
      effects.push(`C:${command}`);
      const port = Number(args.find(arg => arg.startsWith('--https=')).slice(8));
      const act = canvas && canvas.port === port ? canvas.act : work.act;
      const out = res(act);
      if (watch) out.approvalUrl = (act.urls ?? []).find(m.isApprovalUrl) ?? null;
      return out;
    },
  };
}

const opt = v => (v === null || v === undefined ? '-' : hex(String(v)));
const tri = v => (v === undefined ? '-' : b(v));
const markProj = mk => (mk ? `${hex(mk.nodeId)},${mk.servePort},${hex(mk.target)},${mk.canvasPort ?? '-'}` : '-');
const stateProj = s => [PHASES.indexOf(s.phase), s.servePort, opt(s.address), hex(s.command), hex(s.offCommand), opt(s.existingProxy),
  opt(s.approvalUrl), b(s.hint), opt(s.detail), tri(s.owned), tri(s.httpsAllowed), s.suggestedPort ?? '-'].join(';');

async function opAnswer(m, c) {
  const h = host(m, c);
  m.setHost(h);
  const options = { markerPath: MARK, ...(c.view === undefined ? {} : { viewPort: c.view }),
    ...(c.settings === undefined ? {} : { settingsServePort: c.settings }) };
  const one = async () => {
    let s;
    if (c.op === 0) s = await m.readState(c.port, options);
    else if (c.op === 1) s = await m.serveOn(c.port, options);
    else s = await m.serveOff(c.port, { ...options, ...(c.force === undefined ? {} : { force: c.force }) });
    const row = `${stateProj(s)}|${markProj(await m.readOwnedMark(MARK))}|${h.effects.join(';')}`;
    h.effects.length = 0;
    return row;
  };
  const first = await one();
  return c.repeat ? first + '~' + await one() : first;
}

// The harness line: what the host reads and parses (JSON fields with JS typeof checks, the map entries of a parsed
// serve config), never a decision of the ported pieces.
const isObj = v => !!v && typeof v === 'object';
const entries = o => (isObj(o) ? Object.entries(o) : []);
function cfgLine(cfg) {
  const tcp = entries(cfg.TCP).map(([k, v]) => [x(k), b(v), b(v?.HTTPS === true), b(v?.TCPForward),
    b(typeof v?.TCPForward === 'string'), x(v?.TCPForward)].join(' '));
  const web = entries(cfg.Web).map(([k, v]) => {
    const hd = v?.Handlers?.['/'];
    return [x(k), b(hd), b(typeof hd?.Proxy === 'string'), x(hd?.Proxy), b(typeof hd?.Path === 'string'), x(hd?.Path),
      b(typeof hd?.Text === 'string'), list(Object.keys(v?.Handlers ?? {}), x)].join(' ');
  });
  const fun = entries(cfg.AllowFunnel).map(([k, v]) => `${x(k)} ${b(v === true)}`);
  const fg = (isObj(cfg.Foreground) ? Object.values(cfg.Foreground) : []).map(sn => (isObj(sn)
    ? ['1', list(entries(sn.TCP), ([k, v]) => `${x(k)} ${b(v)}`), list(entries(sn.Web), ([k]) => x(k)),
      list(entries(sn.AllowFunnel), ([k]) => x(k))].join(' ')
    : '0 0 0 0'));
  return [tcp.length, ...tcp, web.length, ...web, fun.length, ...fun, fg.length, ...fg].join(' ');
}
function readLine(rd) {
  const st = rd.status, sv = rd.serve;
  const parsed = L.parseJson(st.out ?? '');
  const self = parsed?.Self;
  const be = parsed?.BackendState;
  const id = typeof self?.ID === 'string' && self.ID ? self.ID : null;
  const caps = self?.CapMap;
  const cfg = L.parseJson(sv.out ?? '');
  const code = sv.code === undefined ? 0 : sv.code;
  return [b(parsed), BACKENDS.includes(be) ? BACKENDS.indexOf(be) : 4, x(typeof be === 'string' ? be : 'unknown'),
    b(id), x(id), b(typeof self?.DNSName === 'string'), x(self?.DNSName),
    b(!!caps && typeof caps === 'object' && Object.prototype.hasOwnProperty.call(caps, 'https')),
    b(sv.timedOut), b(code !== null), code ?? 0, x(st.err), x(sv.err), x(sv.out), b(cfg), cfgLine(cfg ?? {})].join(' ');
}
async function markLine(c) {
  const h = host(L, c);
  L.setHost(h);
  const mk = await L.readOwnedMark(MARK);
  if (!mk) return '0 x 0 x -';
  const rawCanvas = JSON.parse(c.markRaw).canvasPort;
  return `1 ${x(mk.nodeId)} ${mk.servePort} ${x(mk.target)} ${Number.isSafeInteger(rawCanvas) ? rawCanvas : '-'}`;
}
function scriptLine(script) {
  const a = script.act;
  const code = a.code === undefined ? 0 : a.code;
  return [list(script.reads, readLine), x(a.err), x(a.out), b(a.timedOut), b(code !== null), code ?? 0,
    list(a.urls ?? [], x)].join(' ');
}
async function opLine(c) {
  return ['O', c.op, b(c.force === true), c.port, b(c.view !== undefined), c.view ?? 0, b(c.settings !== undefined), c.settings ?? 0,
    list(c.files, b), list(c.writes ?? [c.writeOk], b), await markLine(c), b(c.repeat), scriptLine(c),
    c.canvas ? `${c.canvas.port} ${scriptLine(c.canvas)}` : '-'].join(' ');
}

// ---------------------------------------------------------------- T sameTarget, U firstFreePort, P isApprovalUrl, R reason
const simple = {
  T: [(m, c) => String(b(m.sameTarget(c.v, c.port))), c => `T ${x(c.v)} ${c.port}`],
  U: [(m, c) => String(m.firstFreePort({ TCP: Object.fromEntries(c.tcp.map(k => [k, 1])), Web: Object.fromEntries(c.web.map(k => [k, {}])),
    AllowFunnel: Object.fromEntries(c.fun.map(k => [k, true])) }, c.cur) ?? 0),
  c => ['U', c.cur, list(Object.keys(Object.fromEntries(c.tcp.map(k => [k, 1]))), x), list(Object.keys(Object.fromEntries(c.web.map(k => [k, 1]))), x),
    list(Object.keys(Object.fromEntries(c.fun.map(k => [k, 1]))), x)].join(' ')],
  P: [(m, c) => String(b(m.isApprovalUrl(c.v))), c => `P ${x(c.v)}`],
  R: [(m, c) => hex(m.reason(c.v)), c => `R ${x(c.v)}`],
};

// ---------------------------------------------------------------- main
const out = [];
for (const raw of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  const c = dec(raw);
  let answer, harness;
  if (c.k === 'O') { answer = opAnswer; harness = await opLine(c); }
  else if (simple[c.k]) { [answer] = simple[c.k]; harness = simple[c.k][1](c); }
  else throw new Error('judge: case kind ' + c.k);
  const s = await answer(S, c), l = await answer(L, c);
  let tag = '-';
  if (s !== l) {
    const ks = [];
    for (let i = 0; i < K.length; i++) if (await answer(K[i], c) !== l) ks.push(`KD-${i + 1}`);
    tag = ks.join('+') || 'KD-?';
  }
  out.push(`${s}\t${l}\t${tag}\t${harness}`);
}
process.stdout.write(out.join('\n') + '\n');
