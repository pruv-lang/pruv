// LMAP-EK output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>\t<url>` line per case.
// run.py's lair copy holds lair.ts: a prelude standing in for the file's three import lines (see PRELUDE in run.py)
// and then the exact source lines of src/backend/local-providers.ts at 590e20c4 (lines 5-146, asserted line by line).
// spec.ts is lair.ts with the port's rules (README "KD": none differ, so spec.ts is lair.ts; the column is kept so a
// later rule shows up as a count). The file has a TypeScript parameter property (HttpFailure, line 30), which Node's
// strip-only mode refuses, so both files go through `ts.transpileModule` of the typescript package (env LMAPEK_TS, by
// default the Lair checkout's node_modules) with no type checking; the emitted JS keeps the statements as written.
// Cases: `{"t":"norm","value":<any JSON>}` or `{"t":"check","list":[setting...],"resp":[per view answers],"asked":[..]}`.
// A per-view answer maps a request path to `{"u":1}` (fetch throws: unreachable), `{"s":N}` (HTTP N, empty body),
// `{"bad":1}` (unreadable body) or `{"j":<JSON>}`; `/api/show` maps the posted model name to such an answer.
// Output (harness.rs prints the same):
//   norm:  `NULL` | `E:<wire key>` | `L:` + entries `idhex:kind:originhex:enabled` joined by `,`
//   check: views `state:` + models (`namehex/engineModelhex/contextSource/context/maxContext/observed/tools`, `,`) joined
//          by `;`, then `|` opencode providers `keyhex:namehex:baseURLhex:` + models (`namehex=context/output` or
//          `namehex=-`, `,`) joined by `;` (`_` none), then `|` localModelInfo per asked name (`idhex:kind:context` or
//          `-`, `,`). `-` for undefined numbers, `t`/`f`/`-` for tools.
// The third column is the host's URL parse of each norm entry (`new URL(baseUrl)` for a string baseUrl, LMAPBE-G1):
// `1:protocolhex:partsEmpty:pathnamehex:originhex` or `0`, joined by `,` (`_` when the value is not an array).
import { readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const tsPath = process.env.LMAPEK_TS || '/Users/spica4345/Projects/lair/node_modules/typescript';
const ts = createRequire(import.meta.url)(tsPath);
async function load(f) {
  const src = readFileSync(join(lair, f), 'utf8');
  const out = ts.transpileModule(src, { compilerOptions: { module: ts.ModuleKind.ESNext, target: ts.ScriptTarget.ES2022,
    useDefineForClassFields: false } }).outputText;
  const js = join(lair, f.replace(/\.ts$/, '.mjs'));
  writeFileSync(js, out);
  return import(pathToFileURL(js).href);
}
const lairMod = await load('lair.ts');
const specMod = await load('spec.ts');

const hex = s => Buffer.from(String(s), 'utf8').toString('hex') || '-';
const num = v => v === undefined ? '-' : String(v);

let answers = [];
globalThis.fetch = async (url, init) => {
  const u = new URL(url);
  const view = Number(u.hostname.split('.')[0].slice(1));
  const per = answers[view] || {};
  let a = per[u.pathname];
  if (u.pathname === '/api/show') a = (a || {})[JSON.parse(init.body).model];
  if (!a) a = { s: 404 };
  if (a.u) throw new TypeError('fetch failed');
  if (a.s) return new Response('', { status: a.s });
  if (a.bad) return new Response('{not json');
  return new Response(JSON.stringify(a.j));
};

function norm(m, value) {
  try {
    const r = m.normalizeLocalProviderSettings(value);
    if (r === null) return 'NULL';
    return 'L:' + r.map(s => `${hex(s.id)}:${s.kind}:${hex(s.baseUrl)}:${s.enabled ? 1 : 0}`).join(',');
  } catch (e) {
    return `E:${e?.i18n?.key ?? 'other'}`;
  }
}

function urlInfo(value) {
  if (!Array.isArray(value)) return '_';
  return value.map(entry => {
    const v = entry !== null && typeof entry === 'object' && !Array.isArray(entry) ? entry : {};
    if (typeof v.baseUrl !== 'string') return '0';
    let url;
    try { url = new URL(v.baseUrl); } catch { return '0'; }
    const empty = !url.username && !url.password && !url.search && !url.hash ? 1 : 0;
    return `1:${hex(url.protocol)}:${empty}:${hex(url.pathname)}:${hex(url.origin)}`;
  }).join(',') || '_';
}

async function check(m, c) {
  answers = c.resp;
  let views;
  try { views = await m.checkLocalProviders(c.list); } catch (e) { return `THROW:${e?.message}`; }
  const vs = views.map(v => `${v.state}:` + v.models.map(x => [hex(x.name), hex(x.engineModel), x.contextSource,
    num(x.context), num(x.maxContext), num(x.observedContext), x.tools === undefined ? '-' : x.tools ? 't' : 'f'].join('/')).join(','));
  const oc = Object.entries(m.opencodeProviderConfig(views)).map(([k, p]) => `${hex(k)}:${hex(p.name)}:${hex(p.options.baseURL)}:`
    + Object.entries(p.models).map(([n, x]) => `${hex(n)}=${x.limit ? `${x.limit.context}/${x.limit.output}` : '-'}`).join(','));
  const info = c.asked.map(a => { const r = m.localModelInfo(views, a); return r ? `${hex(r.providerId)}:${r.kind}:${num(r.context)}` : '-'; });
  return `${vs.join(';')}|${oc.length ? oc.join(';') : '_'}|${info.join(',')}`;
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const out = [];
for (const c of cases) {
  if (c.t === 'norm') out.push(`${norm(lairMod, c.value)}\t${norm(specMod, c.value)}\t${urlInfo(c.value)}\n`);
  else out.push(`${await check(lairMod, c)}\t${await check(specMod, c)}\t_\n`);
}
process.stdout.write(out.join(''));
