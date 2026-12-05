// LMAP-FE output judge. Usage: node judge.mjs <lair copy dir> <cases.json> [--print-cuts]
// Runs the exact Lair lines of src/backend/code-completion.ts at efbc399e (LMAP-O form: run.py checks every cut piece is a
// run of lines of the copy), plus PROVIDER_MODEL_NAME (provider-accounts.ts) and ID / validAccountId (accounts.ts), with
// the types removed by `ts.transpileModule` of the typescript package (no type check; Node's strip-only mode refuses the
// parameter property of CompletionFailure, as in LMAP-EK). The package is env LMAPFE_TS, else GROK_TS_TRANSPILER (Linux
// lane), else the Lair checkout's node_modules. Host fakes: wire(key) keeps the key; normalizeProviderUrl (not ported, the host's answer) is a fixed
// fake below and the harness line carries the same fake's answer; new URL(..).host is the host parse (LMAPBE-G1).
// Per case it prints `<Lair answer>\t<harness line>`. No known differences: the ports must equal Lair.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { createRequire } from 'node:module';

const [lair, casesPath] = process.argv.slice(2);
const cc = readFileSync(join(lair, 'src/backend/code-completion.ts'), 'utf8');
const pa = readFileSync(join(lair, 'src/backend/provider-accounts.ts'), 'utf8');
const ac = readFileSync(join(lair, 'src/backend/accounts.ts'), 'utf8');

function cut(text, re, what) {
  const m = text.match(re);
  if (!m) throw new Error(`judge: cannot find ${what}`);
  return m[0];
}
const block = (text, start, what, end = '\\}') => cut(text, new RegExp(`^${start}[^]*?^${end}$`, 'm'), what);
const line = (text, start, what) => cut(text, new RegExp(`^${start}.*$`, 'm'), what);

const pieces = [
  line(pa, 'export const PROVIDER_MODEL_NAME = ', 'PROVIDER_MODEL_NAME'),
  line(ac, 'const ID = ', 'ID'),
  line(ac, 'export function validAccountId\\(', 'validAccountId'),
  line(cc, 'const MAX_LINES = ', 'MAX_LINES'),
  line(cc, 'const MAX_TOKENS = ', 'MAX_TOKENS'),
  line(cc, 'const ANTHROPIC_PROBLEM = ', 'ANTHROPIC_PROBLEM'),
  line(cc, 'const API_KEY_PROBLEM = ', 'API_KEY_PROBLEM'),
  line(cc, 'function hostOf\\(', 'hostOf'),
  block(cc, 'export function accountCompletionUrl\\(', 'accountCompletionUrl'),
  block(cc, 'export function directApiBase\\(', 'directApiBase'),
  line(cc, 'const FORMATS: ', 'FORMATS'),
  block(cc, 'export function readCodeCompletionSetting\\(', 'readCodeCompletionSetting'),
  block(cc, 'const MARKERS: ', 'MARKERS', '\\};'),
  block(cc, 'const ALL_MARKERS: ', 'ALL_MARKERS', '\\};'),
  line(cc, 'const EVERY_MARKER: ', 'EVERY_MARKER'),
  block(cc, 'export function completionBody\\(', 'completionBody'),
  block(cc, 'export function cleanCompletion\\(', 'cleanCompletion'),
  line(cc, 'type Failure = ', 'Failure'),
  line(cc, 'class CompletionFailure ', 'CompletionFailure'),
  block(cc, 'function failureText\\(', 'failureText'),
];
if (process.argv[4] === '--print-cuts') {
  process.stdout.write(JSON.stringify(pieces));
  process.exit(0);
}

// normalizeProviderUrl fake: a string that trims to http(s)://<no space or control> is its trimmed text without trailing
// '/'; anything else is refused. The port never sees the value, only this answer.
function fakeNormalize(value) {
  if (typeof value !== 'string') return { error: 'e', errorI18n: 'k' };
  const raw = value.trim();
  if (!/^https?:\/\/[^\u0000- \u007f-\u009f]+$/.test(raw)) return { error: 'e', errorI18n: 'k' };
  return { url: raw.replace(/\/+$/, '') };
}
globalThis.__judge = { wire: key => key, normalizeProviderUrl: fakeNormalize };
const prelude = 'const { wire, normalizeProviderUrl } = globalThis.__judge;\n';
const tail = '\nexport { hostOf, MAX_LINES, MAX_TOKENS, FORMATS, EVERY_MARKER, CompletionFailure, failureText };\n';
const ts = createRequire(import.meta.url)(process.env.LMAPFE_TS || process.env.GROK_TS_TRANSPILER
  || '/Users/spica4345/Projects/lair/node_modules/typescript');
const src = ts.transpileModule(prelude + pieces.join('\n') + tail, { compilerOptions: { module: ts.ModuleKind.ESNext,
  target: ts.ScriptTarget.ES2022, useDefineForClassFields: false } }).outputText;
const L = await import('data:text/javascript,' + encodeURIComponent(src));
if (L.MAX_LINES !== 12 || L.MAX_TOKENS !== 128 || L.EVERY_MARKER.length !== 20) throw new Error('judge: constants');

const ENGINES = ['codex', 'claude', 'grok', 'agy', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor'];
const KINDS = ['api-key', 'custom', 'local'];
const FORMATS = ['suffix', 'qwen', 'codellama', 'deepseek', 'starcoder'];
const FAILS = ['connect', 'status', 'timeout', 'shape', 'large', 'redirect'];
const hex = s => Buffer.from(s, 'utf8').toString('hex');
const x = s => 'x' + hex(s);
const isObj = v => !!v && typeof v === 'object' && !Array.isArray(v);

function answer(c) {
  switch (c.k) {
    case 'h': return 'S' + hex(L.hostOf(c.url));
    case 'a': {
      const config = { kind: KINDS[c.kind], models: [], needsKey: false };
      if (c.base !== null) config.baseUrl = c.base;
      if (c.api !== null) config.api = c.api;
      const r = L.accountCompletionUrl(ENGINES[c.e], config);
      if ('url' in r) return 'O' + hex(r.url);
      return { 'wireEngine.completion.apiKeyAccount': 'E1', 'wireEngine.completion.accountNoAddress': 'E2',
        'wireEngine.completion.anthropicAddress': 'E3' }[r.problemI18n] ?? 'E?';
    }
    case 'd': return 'S' + hex(L.directApiBase(c.v).base);
    case 's': {
      const r = L.readCodeCompletionSetting(c.raw);
      if (r === undefined) return '0';
      return r.source.kind === 'account' ? '1' : '2';
    }
    case 'b': {
      const r = L.completionBody('m', FORMATS[c.f], c.p, c.s);
      return `P${hex(r.prompt)} ${'suffix' in r ? 'S' + hex(r.suffix) : '-'} ${r.stop.map(hex).join(',')} ${r.max_tokens}`;
    }
    case 'c': return 'S' + hex(L.cleanCompletion(c.t, FORMATS[c.f], c.s));
    case 'f': {
      const r = L.failureText(new L.CompletionFailure(FAILS[c.kind], c.status === -1 ? undefined : c.status));
      return 'M' + ['wireEngine.completion.connect', 'wireEngine.completion.status404', 'wireEngine.completion.status',
        'wireEngine.completion.timeout', 'wireEngine.completion.shape', 'wireEngine.completion.large',
        'wireEngine.completion.redirect'].indexOf(r.errorI18n);
    }
  }
  throw new Error('judge: case kind ' + c.k);
}

// Host reads of the unknown setting value (what the host passes to setting_kind).
function settingLine(raw) {
  const o = isObj(raw);
  const v = o ? raw : {};
  const src = v.source;
  const so = isObj(src);
  const s = so ? src : {};
  const model = typeof s.model === 'string' ? s.model : '';
  const kind = s.kind === 'account' ? 0 : s.kind === 'address' ? 1 : -1;
  const acc = typeof s.accountId === 'string' ? s.accountId : '';
  const addrOk = !('error' in fakeNormalize(s.baseUrl));
  const b = t => (t ? 1 : 0);
  return `S ${b(o)} ${b(typeof v.enabled === 'boolean')} ${FORMATS.indexOf(v.format)} ${b(so)} ${b(typeof s.model === 'string')} `
    + `${x(model)} ${kind} ${b(typeof s.accountId === 'string')} ${x(acc)} ${b(addrOk)}`;
}

function harnessLine(c) {
  switch (c.k) {
    case 'h': {
      let host = null;
      try { host = new URL(c.url).host; } catch { /* host parse failed */ }
      return host === null ? 'H 0 x' : `H 1 ${x(host)}`;
    }
    case 'a': return `A ${c.e} ${c.kind} ${x(c.base ?? '')} ${c.api === 'messages' ? 1 : 0}`;
    case 'd': return `D ${x(fakeNormalize(c.v).url)}`;
    case 's': return settingLine(c.raw);
    case 'b': return `B ${c.f} ${x(c.p)} ${x(c.s)}`;
    case 'c': return `C ${c.f} ${x(c.t)} ${x(c.s)}`;
    case 'f': return `F ${c.kind} ${c.status}`;
  }
  throw new Error('judge: case kind ' + c.k);
}

const out = [];
for (const c of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  for (const s of [c.url, c.base, c.v, c.p, c.s, c.t]) {
    if (typeof s === 'string' && s !== Buffer.from(s, 'utf8').toString('utf8')) throw new Error('judge: text is not UTF-8 clean');
  }
  out.push(`${answer(c)}\t${harnessLine(c)}`);
}
process.stdout.write(out.join('\n') + '\n');
