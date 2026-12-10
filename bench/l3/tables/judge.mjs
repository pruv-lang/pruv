// LMAP-D output judge. Usage: node judge.mjs <lair copy dir> <cases.json> <lists.json> -> one expected line per case.
// capabilities.ts, keys.ts and asset-keys.ts run as written: import lines are cut, the shared constants they import
// are cut from their own files at dc75b4738 and put in front, and Node strips the types. The retry decision
// (tunnels.ts:358 and :362) and the executable table rule (verify.ts:81) sit inside Electron/IO code, so the exact
// expression text is cut out of the file and evaluated. The TS lists (ids, keys, codes) go to <lists.json>.
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [lair, casesPath, listsPath] = process.argv.slice(2);
const src = f => readFileSync(join(lair, f), 'utf8');
const must = (m, what) => { if (!m) throw new Error(`cut failed: ${what}`); return m; };
// `export const NAME<: type> = <expr>;` -> `const NAME = <expr>;` (the type annotation dropped, the expression kept)
const cutConst = (file, name) => `const ${name} = ${must(src(file).match(new RegExp(`export const ${name}\\b[^=]*= ([\\s\\S]*?);\\n`)), name)[1]};\n`;
const noImports = text => text.replace(/^import [^;]*;\n/gm, '');
const load = ts => import('data:text/javascript,' + encodeURIComponent(stripTypeScriptTypes(ts)));

const shared = [
  cutConst('src/shared/contracts.ts', 'ENGINE_IDS'),
  cutConst('src/shared/engine-text.ts', 'ENGINE_LANGUAGES'),
  cutConst('src/shared/engine-text.ts', 'ANSWER_LANGUAGE_SETTINGS'),
  cutConst('src/shared/requests/answer-detail.ts', 'ANSWER_DETAILS'),
  cutConst('src/shared/requests/view-options.ts', 'EMPTY_PANE_OPENS'),
  cutConst('src/shared/schedule-lists.ts', 'BUDGET_UNIT_MIN'),
  cutConst('src/shared/schedule-lists.ts', 'BUDGET_UNIT_MAX'),
  cutConst('src/shared/request-budget.ts', 'BUDGET_UNIT_RANGE'),
  cutConst('src/shared/sub-session-types.ts', 'SUB_SESSION_LIMITS'),
  cutConst('src/shared/context-limits.ts', 'AUTO_COMPACT_TOKENS'),
].join('');
const { effectiveCapabilities } = await load(noImports(src('src/backend/delegation/capabilities.ts')));
// validModel/validEffort only run on map entries; the cases give the two map keys `{}` only (LMAPD-G2).
const stubs = 'const validModel = () => { throw new Error("map entry"); }; const validEffort = validModel;\n';
const keys = await load(shared + stubs + noImports(src('src/backend/settings-compare/keys.ts'))
  + 'export { ENGINE_IDS, ANSWER_LANGUAGE_SETTINGS, ANSWER_DETAILS, EMPTY_PANE_OPENS };\n');
const assets = await load(src('src/desktop/update/asset-keys.ts'));

const tunnels = src('src/desktop/remote-routes/tunnels.ts');
const BACKOFF_MS = eval(must(tunnels.match(/const BACKOFF_MS = (\[[^\]]*\]);/), 'BACKOFF_MS')[1]);
const failedWhen = new Function('result', 'entry', 'retries',
  'return ' + must(tunnels.match(/if \((result\.code === 'auth'[^\n]*)\) \{\n\s*publish\(entry, \{ state: 'failed'/), 'failed test')[1] + ';');
const delayOf = new Function('BACKOFF_MS', 'retries', 'return ' + must(tunnels.match(/const delay = ([^;]+);\n\s*retries \+= 1;/), 'delay')[1] + ';');
// tunnels.ts:349-364: failed keeps `retries`; otherwise delay from the count, then `retries += 1`.
function afterRun(code, terminal, permanent, retries) {
  const result = { code, stderr: '', ...(terminal === null ? {} : { terminal }) };
  const entry = { spec: permanent === null ? {} : { permanent: () => permanent } };
  if (failedWhen(result, entry, retries)) return `failed ${retries}`;
  const delay = delayOf(BACKOFF_MS, retries);
  return `retrying ${delay} ${retries + 1}`;
}

const verify = src('src/desktop/update/verify.ts');
const allowedOf = new Function('platform', 'UPDATE_EXECUTABLE_NAMES',
  must(verify.match(/const allowed: readonly string\[\] = ([^;]+);/), 'allowed')[1].replace(/^/, 'return ') + ';');

// The TS lists the port's enums follow (run.py checks its tables against these).
const union = (text, name) => must(text.match(new RegExp(`export type ${name} =([\\s\\S]*?);`)), name)[1]
  .replace(/\/\/[^\n]*/g, '').match(/'[^']*'/g).map(s => s.slice(1, -1));
const tunnelExtra = union(tunnels, 'TunnelCode').filter(Boolean);
writeFileSync(listsPath, JSON.stringify({
  engines: keys.ENGINE_IDS,
  settingKeys: Object.keys(keys.SETTING_KEYS),
  groups: Object.values(keys.SETTING_KEYS).map(s => s.group),
  assets: [...assets.DESKTOP_ASSET_KEYS, ...assets.LINK_ASSET_KEYS],
  tunnelCodes: [...union(src('src/remote/ssh-route.ts'), 'SshFailureCode'), ...union(src('src/remote/shared.ts'), 'RemoteCloudflareCode'), ...tunnelExtra],
  backoff: BACKOFF_MS,
}));

function jsValue(v) {
  switch (v.t) {
    case 'num': return v.v;
    case 'nan': return NaN;
    case 'inf': return v.neg ? -Infinity : Infinity;
    case 'neg0': return -0;
    case 'big': return Number(BigInt(v.v));
    case 'str': return v.v;
    case 'null': return null;
    case 'undef': return undefined;
    case 'bool': return v.v;
    case 'arr': return v.v.map(jsValue);
    case 'obj': return Object.fromEntries(Object.entries(v.v).map(([k, x]) => [k, jsValue(x)]));
    default: throw new Error(`bad value ${JSON.stringify(v)}`);
  }
}

// keys.ts lists per choice key; 'recovery.onLimit' has its list inline at keys.ts (the `oneOf([...] as const)` literal).
const CHOICES = {
  answerLanguage: keys.ANSWER_LANGUAGE_SETTINGS, answerDetail: keys.ANSWER_DETAILS, emptyPaneOpen: keys.EMPTY_PANE_OPENS,
  'recovery.onLimit': ['stop', 'wait', 'fallback'], 'newChat.engine': keys.ENGINE_IDS,
};
function setting(name, v) {
  if (!Object.hasOwn(keys.SETTING_KEYS, name)) return 'none'; // settings-compare/requests.ts:52
  const spec = keys.SETTING_KEYS[name];
  const r = spec.parse(jsValue(v));
  const at = Object.keys(keys.SETTING_KEYS).indexOf(name);
  let s;
  if (r === undefined) s = 'invalid';
  else if (r === null) s = 'null';
  else if (typeof r === 'boolean') s = String(r);
  else if (typeof r === 'number') s = `i:${r}`;
  else if (typeof r === 'string') { const i = CHOICES[name].indexOf(r); if (i < 0) throw new Error('choice'); s = `c:${i}`; }
  else if (name === 'requestBudget') s = 'budget';
  else s = 'object';
  return `${at} ${spec.group} ${s}`;
}

function capsLine(engine, mode) {
  const c = effectiveCapabilities(engine, mode);
  if (c.appTools || c.priorResults || c.followup) throw new Error('a worker with app tools');
  return `${c.files} ${c.shell} ${c.write} ${c.web} ${c.commandOutputLimit ?? 'none'}`;
}

const all = [...assets.DESKTOP_ASSET_KEYS, ...assets.LINK_ASSET_KEYS];
const out = [];
for (const c of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  if (c.p === 'E') { const i = keys.ENGINE_IDS.indexOf(c.name); out.push(i < 0 ? 'none' : String(i)); }
  else if (c.p === 'C') out.push(capsLine(c.engine, c.mode));
  else if (c.p === 'S') out.push(setting(c.name, c.v));
  else if (c.p === 'A') { const i = all.indexOf(c.name); out.push(i < 0 ? 'none' : `${i} ${assets.DESKTOP_ASSET_KEYS.includes(c.name) ? 1 : 0}`); }
  else if (c.p === 'X') out.push(allowedOf(c.platform, assets.UPDATE_EXECUTABLE_NAMES).includes(c.name) ? '1' : '0');
  else if (c.p === 'T') out.push(afterRun(c.code, c.terminal, c.permanent, c.retries));
  else throw new Error(`bad case ${c.p}`);
}
process.stdout.write(out.join('\n') + '\n');
