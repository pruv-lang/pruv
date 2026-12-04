// LMAP-ER output judge. Usage: node judge.mjs <lair copy dir> <cases.json> [--print-cuts]
// Runs the exact Lair lines of src/backend/app-action-catalog.ts at 5ee126a9 (LMAP-O form: run.py checks every cut
// piece is a run of lines of the copy) with the types stripped, twice: `ts` as written and `spec`, the same lines with
// the README "Intent / bug / accident" rules applied (KD-1: OUTCOME_COMMON read with Object.hasOwn; KD-2: the query and
// name lowercase is an ASCII fold). Per case it prints `<ts>\t<spec>\t<harness line>`. The harness line is the host prep:
// channel codes, the policy-table answer, the `unknown` result record read into the 30 field slots of outcome_code,
// the describe text join and key join of each entry. Strings are written as `x<UTF-8 hex>`.
// The other Lair modules the file imports (policy tables, describe / english tables, appActionEffect, the channel list)
// are stand-ins set per case through setWorld (not Lair lines).
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [lair, casesPath] = process.argv.slice(2);
const src = readFileSync(join(lair, 'src/backend/app-action-catalog.ts'), 'utf8');

function cut(re, what) {
  const m = src.match(re);
  if (!m) throw new Error(`judge: cannot find ${what}`);
  return m[0];
}
const block = (start, what) => cut(new RegExp(`^${start}[^]*?^\\}$`, 'm'), what);
const line = (start, what) => cut(new RegExp(`^${start}.*$`, 'm'), what);
const until = (start, end, what) => cut(new RegExp(`^${start}[^]*?^${end}$`, 'm'), what);

const pieces = [
  line('const indexes = ', 'indexes'),
  block('export function getAppAction\\(', 'getAppAction'),
  block('export function appActionSummary\\(', 'appActionSummary'),
  line('const VIEW_NAME = ', 'VIEW_NAME'),
  block('export function defaultAppActionBase\\(', 'defaultAppActionBase'),
  line('const CHANNEL_RANK: ', 'CHANNEL_RANK'),
  line('const CHANNEL_ORDER: ', 'CHANNEL_ORDER'),
  block('export function screenGrade\\(', 'screenGrade'),
  block('function entryEffect\\(', 'entryEffect'),
  block('function found\\(', 'found'),
  until('const OUTCOME_COMMON: ', '\\};', 'OUTCOME_COMMON'),
  line('const SCREEN_CODES: ', 'SCREEN_CODES'),
  block('function judgeProjectFiles\\(', 'judgeProjectFiles'),
  block('function judgeBoards\\(', 'judgeBoards'),
  block('function judgeHistoryApp\\(', 'judgeHistoryApp'),
  block('function judgeSaves\\(', 'judgeSaves'),
  until('const PARTIAL_APP_ACTIONS: ', '\\]\\);', 'PARTIAL_APP_ACTIONS'),
  block('export function judgeAppActionOutcome\\(', 'judgeAppActionOutcome'),
  block('export function findAppActions\\(', 'findAppActions'),
];
if (process.argv[4] === '--print-cuts') {
  process.stdout.write(JSON.stringify(pieces));
  process.exit(0);
}

// Stand-ins for the imports (not Lair lines).
const PRELUDE = `
// The channel list (fixed: CHANNEL_ORDER is computed when the module loads), deliberately not in rank order.
const APP_ACTION_CHANNELS = ['notes', 'request', 'screen', 'bridge', 'changes', 'memory', 'common-memory', 'project-files',
  'common-rules', 'project-rules', 'comments', 'coedit', 'boards', 'history', 'app'];
let REQUEST_POLICY = {}, COMMENT_ACTIONS = {}, COEDIT_ACTIONS = {}, NOTE_CHANNELS = {};
let BOARD_CHANNELS = {}, HISTORY_CHANNELS = {}, APP_SETTING_CHANNELS = {}, DESCRIBED_APP_ACTIONS = new Set(), W = {};
export function setWorld(w) {
  W = w;
  ({ request: REQUEST_POLICY = {}, comments: COMMENT_ACTIONS = {}, coedit: COEDIT_ACTIONS = {},
     notes: NOTE_CHANNELS = {}, boards: BOARD_CHANNELS = {}, history: HISTORY_CHANNELS = {}, app: APP_SETTING_CHANNELS = {} } = w);
  DESCRIBED_APP_ACTIONS = new Set(w.described ?? []);
}
const own = (o, k) => (o && Object.hasOwn(o, k) ? o[k] : undefined);
const describeAppAction = (name, language) => own(own(W.desc, language), name);
const englishAppAction = name => own(W.english, name);
const appActionEffect = (name, args, base, language) => ({ effect: W.effectOf(name, base) });
const asciiLower = s => s.replace(/[A-Z]/g, c => String.fromCharCode(c.charCodeAt(0) + 32));
`;
const EXPORTS = '\nexport { getAppAction, appActionSummary, defaultAppActionBase, screenGrade, entryEffect, judgeAppActionOutcome, findAppActions, CHANNEL_ORDER };\n';
const SPEC = [
  ["OUTCOME_COMMON[outcome] ?? 'unknown'", "(Object.hasOwn(OUTCOME_COMMON, outcome) ? OUTCOME_COMMON[outcome] : undefined) ?? 'unknown'"],
  ['query.toLowerCase()', 'asciiLower(query)'],
  ['entry.name.toLowerCase()', 'asciiLower(entry.name)'],
];
const body = pieces.map(p => p.replace(/^export /, '')).join('\n');
let specBody = body;
for (const [a, b] of SPEC) {
  if (specBody.split(a).length !== 2) throw new Error(`judge: spec edit ${a}`);
  specBody = specBody.replace(a, b);
}
const load = async text => import('data:text/javascript,' + encodeURIComponent(stripTypeScriptTypes(PRELUDE + text + EXPORTS)));
const mods = [await load(body), await load(specBody)];

const hex = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const str = v => hex(typeof v === 'string' ? v : '');
const RANK = { request: 0, changes: 1, bridge: 2, 'project-files': 3, 'common-memory': 4, memory: 5, 'common-rules': 6,
  'project-rules': 7, comments: 8, coedit: 9, notes: 10, boards: 11, history: 12, app: 13, screen: 14 };
const chCode = ch => (typeof ch === 'string' && Object.hasOwn(RANK, ch) ? RANK[ch] : -1);
const EFFECT = { read: 0, low: 1, change: 2, closed: 3 };
const GRADE = { closed: 0, view: 1, setting: 2, read: 3, change: 4 };
const OUTCOME = { done: 0, accepted: 1, blocked: 2, conflict: 3, partial: 4, failed: 5, unknown: 6 };
const enc = v => (typeof v === 'string' ? v : 'T:' + typeof v);
// The world a case runs in: effectOf is a fixed function of (name, base) so the host can repeat it.
function world(w) {
  return { ...w, effectOf: (name, base) => ['read', 'low', 'change', 'closed'][(name.length + (base === 'read' ? 0 : 1)) % 4] };
}

// Host: does the channel's policy table say `view` for this kind (request / comments / coedit / notes / boards /
// history / app); the rest of defaultAppActionBase is the port's.
function tableView(w, ch, kind) {
  const tab = { request: w.request, comments: w.comments, coedit: w.coedit }[ch];
  if (tab) return Object.hasOwn(tab, kind) && (ch === 'request' ? tab[kind].access : tab[kind]) === 'view';
  const chan = { notes: w.notes, boards: w.boards, history: w.history, app: w.app }[ch];
  if (chan) return (chan ?? {})[`lair:${kind}`] === 'view';
  return false;
}

// Number class: 0 not a number, 1 > 0, 2 <= 0, 3 NaN.
const ncls = v => (typeof v !== 'number' ? 0 : Number.isNaN(v) ? 3 : v > 0 ? 1 : 2);
const alen = v => (Array.isArray(v) ? v.length : -1);
function outcomeFields(r) {
  const isRec = r !== null && typeof r === 'object' && !Array.isArray(r);
  const o = isRec ? r : {};
  const err = o.error;
  const errTag = typeof err === 'string' ? 1 : err === undefined || err === null || err === false ? 0 : 2;
  const failed = o.failed;
  const failedKeys = failed !== null && typeof failed === 'object' && !Array.isArray(failed) ? Object.keys(failed).length : 0;
  const tri = v => (v === true ? 1 : v === false ? 2 : 0);
  const f = [isRec ? 1 : 0, o.ok === false ? 1 : 0, o.partial === true ? 1 : 0, errTag, o.enabled === true ? 1 : 0,
    o.registered === false ? 1 : 0, o.record?.enabled === true ? 1 : 0, o.record?.registered === false ? 1 : 0,
    o.supported === false ? 1 : 0, o.isDefault === false ? 1 : 0, ncls(o.failedCount), alen(failed), failedKeys,
    ncls(o.removed), ncls(o.imported), o.accepted === false ? 1 : 0,
    o.conflict === undefined || o.conflict === null ? 0 : o.conflict === true ? 1 : 2, alen(o.consent), tri(o.trashed),
    isRec && 'trash' in o ? 1 : 0, o.comments?.failed === true ? 1 : 0, ncls(o.conflictCount), alen(o.conflicts),
    ncls(o.appliedCount), alen(o.applied), ncls(o.skippedCount), alen(o.skipped), ncls(o.addedCount), alen(o.added),
    isRec && 'outcome' in o ? 1 : 0];
  const actions = Array.isArray(o.results) ? o.results.map(item => item?.action) : [];
  return [...f, str(o.code), str(o.status), str(err), str(o.save?.kind), str(o.outcome), actions.length, ...actions.map(str)];
}

function run(m, c) {
  const w = world(c.w ?? {});
  m.setWorld(w);
  const v = c.v;
  switch (c.k) {
    case 'I': {
      const cat = v.names.map(name => ({ name, channel: 'request', kind: 'k', params: { properties: {} } }));
      return String(cat.indexOf(m.getAppAction(cat, v.name)));
    }
    case 'S': {
      // String objects, so the result shows which source it came from ("" counts as present for ??).
      const tag = x => (x === undefined || x === null ? x : new String(x));
      const d = tag(v.d), e = tag(v.e), o = tag(v.o);
      m.setWorld({ ...w, desc: { [v.lang]: { [v.name]: d } }, english: { [v.name]: e } });
      const got = m.appActionSummary({ name: v.name, doc: o, channel: 'request', kind: 'k', params: { properties: {} } }, v.lang);
      return String(got === d ? 0 : got === e ? 1 : got === o ? 2 : got === v.name ? 3 : 9);
    }
    case 'B': return m.defaultAppActionBase({ name: 'x.' + v.kind, channel: v.channel, kind: v.kind }) === 'read' ? '0' : '1';
    case 'G': {
      const entry = { name: v.name, channel: v.channel, kind: v.kind, ai: v.ai, params: { properties: {} } };
      const g = m.screenGrade(entry);
      return `${g === undefined ? -1 : GRADE[g]}:${EFFECT[m.entryEffect(entry, 'ko')]}`;
    }
    case 'O': return String(OUTCOME[m.judgeAppActionOutcome(v.name, v.result)] ?? 'X:' + enc(m.judgeAppActionOutcome(v.name, v.result)));
    case 'F': {
      const out = m.findAppActions(v.catalog, v.query, v.lang, v.limit).map(x => v.catalog.indexOf(x.entry));
      return out.length ? out.join(',') : '-';
    }
    default: throw new Error(`judge: kind ${c.k}`);
  }
}

function host(c) {
  const w = world(c.w ?? {});
  const v = c.v;
  switch (c.k) {
    case 'I': return ['I', hex(v.name), v.names.length, ...v.names.map(hex)].join(' ');
    case 'S': {
      const has = x => (x !== undefined && x !== null ? 1 : 0);
      return ['S', v.lang === 'ko' ? 1 : 0, has(v.d), has(v.e), has(v.o)].join(' ');
    }
    case 'B': return ['B', chCode(v.channel), str(v.kind), tableView(w, v.channel, v.kind) ? 1 : 0].join(' ');
    case 'G':
      // Host: appActionEffect(..).effect for either base; the harness picks it with the port's base_code.
      return ['G', chCode(v.channel), str(v.ai), str(v.kind), tableView(w, v.channel, v.kind) ? 1 : 0,
        EFFECT[w.effectOf(v.name, 'read')], EFFECT[w.effectOf(v.name, 'change')]].join(' ');
    case 'O': return ['O', str(v.name), ...outcomeFields(v.result)].join(' ');
    case 'F': {
      const parts = ['F', hex(v.query), Math.floor(v.limit), v.catalog.length];
      const described = new Set(w.described ?? []);
      for (const e of v.catalog) {
        const own_ = (o, k) => (o && Object.hasOwn(o, k) ? o[k] : undefined);
        const text = [own_(own_(w.desc, 'ko'), e.name), own_(own_(w.desc, 'en'), e.name), own_(w.english, e.name), e.doc]
          .filter(Boolean).join(' ').toLowerCase();
        const keys = Object.keys(e.params.properties).map(k => k.toLowerCase()).join(' ');
        parts.push(hex(e.name), hex(text), hex(keys), chCode(e.channel), described.has(e.name) ? 1 : 0);
      }
      return parts.join(' ');
    }
  }
}

const out = [];
for (const c of JSON.parse(readFileSync(casesPath, 'utf8'), (k, x) => (x === '__NaN__' ? NaN : x))) {
  out.push(`${run(mods[0], c)}\t${run(mods[1], c)}\t${host(c)}`);
}
process.stdout.write(out.join('\n') + '\n');
