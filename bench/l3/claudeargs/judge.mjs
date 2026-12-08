// LMAP-UK output judge. Usage: node judge.mjs <lair copy dir> <cases.json> [--print-cuts]
// Runs exact runs of Lair lines (types stripped; src/backend/claude-cli.ts, plus hostWithin of src/shared/web-sources.ts and
// LIGHT_DISALLOWED_CLAUDE_TOOLS of src/backend/local-context.ts at e462eb0f9). Host stubs (prelude): channelSettings /
// claudeSkillOverrides / appInstructions, wire, WireError, localLightRun, webHost, engineText. isAbsolute is node:path posix (the judge runs on
// Linux / macOS). Per case it prints `<spec answer>\t<lair answer>\t<harness line>`. Spec = Lair with two spec edits in readContextUsage:
//  - KD-1: an own-key lookup of RULE_KINDS (Lair reads the prototype: type 'constructor' / 'toString' gives a function as kind);
//  - KD-2: the 40-unit label never ends in half a surrogate pair (Lair slice can; UTF-8 text cannot hold it).
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [lair, casesPath] = process.argv.slice(2);
const read = f => readFileSync(join(lair, f), 'utf8').split('\n');
const cli = read('src/backend/claude-cli.ts');
const web = read('src/shared/web-sources.ts');
const loc = read('src/backend/local-context.ts');
const from = (lines, re) => { const i = lines.findIndex(l => re.test(l)); if (i < 0) throw new Error('judge: no line ' + re); return i; };
const block = (lines, re) => { const i = from(lines, re); let j = i; while (lines[j] !== '}') j++; return lines.slice(i, j + 1).join('\n'); };
const one = (lines, re) => lines[from(lines, re)];
const run = (lines, a, b) => lines.slice(from(lines, a), from(lines, b) + 1).join('\n');
const pieces = [
  run(cli, /^export const SESSION_ID/, /^export const MODEL/),
  run(cli, /^const TOOLS = /, /^const ASK = /),
  one(cli, /^export const EPHEMERAL_ENV/),
  block(cli, /^export function claudeArgs/),
  block(cli, /^function rewindMessageId/),
  block(cli, /^export function claudeWebScopeVerdict/),
  block(cli, /^function object\(/),
  one(cli, /^function text\(/),
  one(cli, /^const RULE_KINDS/),
  block(cli, /^export function readContextUsage/),
  block(cli, /^function toolsOf/),
  block(cli, /^function relaysOf/),
  one(cli, /^const CLAUDE_COMPACT_RESERVE_TOKENS/),
  block(cli, /^function buildSpec/),
  block(cli, /^function fingerprintArgs/),
  block(web, /^export function hostWithin/),
  one(loc, /^export const LIGHT_DISALLOWED_CLAUDE_TOOLS/),
];
if (process.argv[4] === '--print-cuts') { process.stdout.write(JSON.stringify(pieces)); process.exit(0); }

const prelude = `import { join, isAbsolute } from 'node:path';
const APP_MCP_SERVER = 'lair_app';
class WireError extends Error { constructor(key, ko) { super(ko); this.key = key; } }
const wire = k => k;
const channelSettings = () => ({});
const claudeSkillOverrides = () => ({});
const appInstructions = () => 'PROMPT';
const localLightRun = p => p === 'L';
const webHost = u => (u === '' ? undefined : u);
const engineText = () => ({ outsideSites: () => 'OUT' });
const ENGINE_TEXT = { webPolicy: 0 };
`;
const tail = '\nexport { buildSpec, fingerprintArgs, relaysOf };\n';
const load = src => import('data:text/javascript,' + encodeURIComponent(stripTypeScriptTypes(prelude + src + tail)));
const L = await load(pieces.join('\n'));
const OLD1 = 'const kind = RULE_KINDS[type] ?? \'other\';';
const OLD2 = 'label: type.slice(0, 40)';
const all = pieces.join('\n');
if (all.split(OLD1).length !== 2 || all.split(OLD2).length !== 2) throw new Error('judge: spec edit lines not found');
const specSrc = all.replace(OLD1, "const kind = Object.hasOwn(RULE_KINDS, type) ? RULE_KINDS[type] : 'other';")
  .replace(OLD2, 'label: cut40(type)');
const S = await load("const cut40 = s => { let t = s.slice(0, 40); const c = t.charCodeAt(t.length - 1); return c >= 0xd800 && c <= 0xdbff ? t.slice(0, -1) : t; };\n" + specSrc);

const hex = s => Buffer.from(s, 'utf8').toString('hex');
const x = s => 'x' + hex(s);
const opt = v => (v === null || v === undefined ? '-' : x(v));
const lst = a => (a.length ? a.map(hex).join(',') : '_');
const b = v => (v ? 1 : 0);
const modeCh = m => (m === undefined || m === null ? '-' : m === 'research' ? 'r' : m === 'plan' ? 'p' : 'w');
const fixInput = c => ({ model: c.model, threadId: c.thread ?? undefined, instructionLanguage: 'ko', projectPath: '/p', mode: c.mode ?? undefined, effort: c.effort ?? undefined,
  ephemeral: c.eph, scratchDirectory: c.scratch ?? undefined, participantRun: c.part ? {} : undefined, userMcp: c.userMcp, web: { off: c.webOff }, forkThread: c.fork,
  rewind: c.rewind === null || c.rewind === undefined ? undefined : { messageId: c.rewind }, folders: c.folders ?? [], account: { provider: c.light ? 'L' : 'N' },
  mcpRelays: c.relays ? [{ slug: 'r' }] : undefined, autoCompactTokens: c.tokens ?? undefined, appTools: undefined });
const argsOf = (m, c) => m.claudeArgs(c.model, c.thread === null || c.thread === undefined ? undefined : c.thread,
  { instructionLanguage: 'ko', mode: c.mode ?? undefined, effort: c.effort ?? undefined, ephemeral: c.eph, participant: c.part, userMcp: c.userMcp, web: { off: c.webOff },
    fork: c.fork, rewindAt: c.rewind ?? undefined });
const specErr = (m, c) => { try { m.buildSpec(fixInput({ ...c, light: false }), 'bin', {}); return 'N'; } catch (e) { return 'E' + ['wireEngine.compaction.badModel', 'wireEngine.claude.badResumeThread', 'wireEngine.run.ephemeralNoResume', 'wireEngine.claude.ephemeralNoScratch'].indexOf(e.key); } };
const body = c => (c.hasList ? { memoryFiles: c.items.map(it => (it === null ? null : { path: it.p ?? 7, type: it.t ?? 7 })) } : c.notList ? { memoryFiles: 'x' } : {});
const ruleAns = r => (r === undefined ? 'U' : 'R' + (r.files.length ? r.files.map(f => `${hex(f.path)}:${['user', 'project', 'local', 'managed', 'memory', 'other'].indexOf(f.kind)}:${f.label === undefined ? '-' : hex(f.label)}`).join(',') : '_'));

function answer(m, c) {
  switch (c.k) {
    case 'TL': { const a = argsOf(m, { model: 'default', webOff: c.webOff, part: c.part }); return 'L' + lst(a[a.indexOf('--tools') + 1].split(',')); }
    case 'CA': return 'L' + lst(argsOf(m, c));
    case 'WV': { const r = m.claudeWebScopeVerdict(c.tool, { url: c.host ?? 7, blocked_domains: ['z'] }, c.sites, 'ko'); return r.behavior === 'deny' ? 'D' : r.updatedInput.allowed_domains ? 'S' : 'P'; }
    case 'FA': return 'L' + lst(m.fingerprintArgs(c.args));
    case 'RC': return ruleAns(m.readContextUsage(body(c)));
    case 'SC': return specErr(m, c);
    case 'RO': return b(m.relaysOf(fixInput({ ...c, model: 'm', mcpRelays: c.relays }))) ? 'T' : 'F';
    case 'LT': { const i = fixInput({ ...c, model: 'm', thread: null, rewind: null, scratch: null, eph: false }); const s = m.buildSpec(i, 'bin', {}); return 'L' + lst(s.args.slice(argsOf(m, { model: 'm', participant: c.part, part: c.part }).length)); }
    case 'CW': { const s = m.buildSpec(fixInput({ model: 'm', tokens: c.tokens }), 'bin', {}); const v = s.env.CLAUDE_CODE_AUTO_COMPACT_WINDOW; return v === undefined ? 'N' : 'S' + hex(v); }
    default: throw new Error('judge: case kind ' + c.k);
  }
}
function harnessLine(c) {
  switch (c.k) {
    case 'TL': return `TL ${b(c.webOff)} ${b(c.part)}`;
    case 'CA': { const a = argsOf(L, c); const settings = a[a.indexOf('--settings') + 1];
      return `CA ${x(c.model)} ${opt(c.thread)} ${modeCh(c.mode)} ${opt(c.effort)} ${b(c.eph)} ${b(c.part)} ${b(c.userMcp)} ${b(c.webOff)} ${b(c.fork)} ${opt(c.rewind)} ${x(settings)} ${x('PROMPT')}`; }
    case 'WV': return `WV ${x(c.tool)} ${opt(c.host)} ${c.sites.length} ${c.sites.map(x).join(' ')}`.trimEnd();
    case 'FA': return `FA ${c.args.length} ${c.args.map(x).join(' ')}`.trimEnd();
    case 'RC': return `RC ${b(c.hasList)} ${c.items.length} ${c.items.map(it => (it === null ? '- -' : `${opt(it.p)} ${opt(it.t)}`)).join(' ')}`.trimEnd();
    case 'SC': return `SC ${x(c.model)} ${opt(c.thread)} ${b(c.eph)} ${opt(c.scratch)}`;
    case 'RO': return `RO ${b(c.part)} ${b(c.relays)} ${modeCh(c.mode)} ${b(c.eph)}`;
    case 'LT': return `LT ${c.folders.length} ${c.folders.map(x).join(' ')} ${b(c.part)} ${b(c.light)}`.replace('  ', ' ');
    case 'CW': return `CW ${c.tokens === null ? '-' : c.tokens}`;
    default: throw new Error('judge: case kind ' + c.k);
  }
}
const clean = s => typeof s !== 'string' || s === Buffer.from(s, 'utf8').toString('utf8');
const out = [];
for (const c of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  for (const s of [c.model, c.thread, c.effort, c.rewind, c.host, c.scratch, c.tool, ...(c.sites || []), ...(c.args || []), ...(c.folders || []), ...(c.items || []).flatMap(it => (it ? [it.p, it.t] : []))]) {
    if (!clean(s)) throw new Error('judge: text is not UTF-8 clean');
  }
  out.push(`${answer(S, c)}\t${answer(L, c)}\t${harnessLine(c)}`);
}
process.stdout.write(out.join('\n') + '\n');
