import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

// Runs the exact Lair lines (src/backend/engine-install.ts, assembled and sha256-checked by run.py) with host stubs and
// prints one answer line per case. Stubs: ENGINE_COMMANDS (per-case install commands), ENGINE_LABELS, wire (returns
// {key, args}), WireError (keeps the key), process.platform and process.env (set per case).
// A case with `kd: true` is answered by the known-difference (KD) spec: the same lines with mergePlanEnv comparing names
// after ASCII upper-casing (JS toUpperCase also folds non-ASCII letters, e.g. 'ß' -> 'SS', 'ı' -> 'I').
// `--count` reports the cases where JS and the spec disagree.
const [source, data, mode] = process.argv.slice(2);
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';

globalThis.ENGINE_COMMANDS = {};
globalThis.ENGINE_LABELS = { claude: 'Claude Code', codex: 'Codex', opencode: 'OpenCode', gemini: 'Gemini CLI', grok: 'Grok', kiro: 'Kiro' };
globalThis.wire = (key, args) => ({ key, args });
globalThis.WireError = class WireError extends Error { constructor(text) { super(text.key); this.key = text.key; } };
globalThis.asciiUpper = text => text.replace(/[a-z]+/g, run => run.toUpperCase());
const setPlatform = windows => Object.defineProperty(process, 'platform', { value: windows ? 'win32' : 'linux', configurable: true });
const setEnv = env => Object.defineProperty(process, 'env', { value: env, configurable: true, writable: true });

const javascript = stripTypeScriptTypes(readFileSync(source, 'utf8'), { mode: 'strip' });
let swaps = 0;
const specJavascript = javascript.split('\n').map(line => {
  if (line.includes('existing.toUpperCase() === key.toUpperCase()')) {
    swaps++;
    return line.replace('existing.toUpperCase() === key.toUpperCase()', 'globalThis.asciiUpper(existing) === globalThis.asciiUpper(key)');
  }
  return line;
}).join('\n');
if (swaps !== 1) throw new Error(`KD swaps matched ${swaps} lines, expected 1`);
const load = async code => import('data:text/javascript;base64,' + Buffer.from(code).toString('base64'));
const api = await load(javascript);
const specApi = await load(specJavascript);

const snapOf = (tail, raws) => ({ tail, rawTails: new Map(raws.map((text, i) => ['s' + i, text])) });
const argText = args => args === undefined ? '-' : hex(args.lines ?? args.line ?? '');

function run(c, spec) {
  const a = spec ? specApi : api;
  switch (c.op) {
    case 'K': {
      setPlatform(c.windows);
      ENGINE_COMMANDS[c.engine] = { install: { unix: c.unix, windows: c.win } };
      try {
        return 'cmd ' + hex(a.manualInstallCommand(c.engine));
      } catch (error) {
        if (!(error instanceof WireError)) throw error;
        return 'err ' + error.key;
      }
    }
    case 'S': {
      const output = { tail: () => c.tail, rawTails: () => new Map() };
      return hex(a.buildSnap(output, c.omission).tail);
    }
    case 'D': {
      setPlatform(c.windows);
      ENGINE_COMMANDS[c.engine] = { install: { unix: c.unix, windows: c.win } };
      const out = a.detailOf(c.engine, c.kind, snapOf(c.tail, c.raws), c.fallback ?? undefined);
      const i18n = out.detailI18n;
      return [hex(out.detail), i18n ? i18n.key : '-', argText(i18n?.args),
        i18n?.args?.command === undefined ? '~' : hex(i18n.args.command)].join('|');
    }
    case 'P': {
      const tails = snapOf('', c.raws).rawTails;
      setPlatform(false);
      ENGINE_COMMANDS.claude = { install: { unix: 'u', windows: 'w' } };
      return `${Number(a.policyCommand(tails, 'claude') !== undefined)} ${Number(a.execPolicyHit(tails))}`;
    }
    case 'Q': return hex(a.quoteWinArg(c.arg));
    case 'F': return String(a.fileReplaced({ pos: c.pos, stat: { dev: c.tdev, ino: c.tino } }, { size: c.size, dev: c.dev, ino: c.ino }));
    case 'H': return a.phaseOfStage(c.stage);
    case 'W': {
      setPlatform(true);
      ENGINE_COMMANDS.claude = { install: { unix: 'u', windows: 'w' } };
      return a.mapWindows('claude', { why: c.why, code: c.code, snap: snapOf('', []) }, c.stage, false).kind;
    }
    case 'R': {
      const out = a.planResult({ why: c.why, code: c.code, snap: snapOf(c.tail, ['raw']) });
      return [out.ok, out.kind, hex(out.detail), out.detailI18n ? out.detailI18n.key : '-', argText(out.detailI18n?.args), 'raw' in out].join('|');
    }
    case 'C': {
      const result = { ok: c.ok, kind: c.kind, detail: c.detail, detailI18n: { key: 'orig' }, tail: c.tail };
      if (c.raw !== null) result.raw = c.raw;
      const out = a.classifyUpdateFailure(result, 'CMD');
      return `${out.detailI18n.key}|${out.command === undefined ? '~' : hex(out.command)}`;
    }
    case 'E': {
      setPlatform(c.windows);
      const env = {};
      for (const [key, value] of c.base) env[key] = value;
      setEnv(env);
      const merged = a.mergePlanEnv(Object.fromEntries(c.extra));
      return Object.entries(merged).map(([key, value]) => `${hex(key)}=${hex(value)}`).join(',') || '-';
    }
    case 'N': {
      const wireText = a.notFoundWire(c.engine, c.tail);
      return `${hex(a.notFoundDetail(c.engine, c.tail))}|${hex(wireText.args.name)}|${hex(wireText.args.line)}`;
    }
    default: throw new Error('op ' + c.op);
  }
}

const cases = JSON.parse(readFileSync(data, 'utf8'));
const lines = [];
let differ = 0;
for (const c of cases) {
  const answer = run(c, c.kd === true);
  if (c.kd === true && run(c, false) !== answer) differ += 1;
  lines.push(answer);
}
console.log(lines.join('\n'));
if (mode === '--count') console.error(`kd-differ ${differ}`);
