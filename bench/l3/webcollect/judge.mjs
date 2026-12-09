import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

// Runs the exact Lair lines (src/shared/evidence-types.ts WEB_EVIDENCE_LIMITS; src/shared/web-sources.ts `const L`,
// hostWithin, WebEngineEvent .. collectWebRecords, findSourceByKey; assembled and sha256-checked by run.py) with host
// stubs `webKey` / `webHost` that read the case's url -> key / host tables (the full URL parse stays in the host,
// LMAPBE-G1), and prints one answer line per case. Every case is answered by the known-difference (KD) spec: the same
// lines with `clip` cutting at a whole character (JS keeps a lone high surrogate when the cut splits an astral pair; the
// port drops that char). `--count` prints how many cases JS and the spec disagree.
const [source, data, mode] = process.argv.slice(2);
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';

let c = {};
globalThis.webKey = url => c.keys[url] ?? undefined;
globalThis.webHost = url => c.hosts?.[url] ?? undefined;

const javascript = stripTypeScriptTypes(readFileSync(source, 'utf8'), { mode: 'strip' });
const CUT = '  return t.length > max ? t.slice(0, max) : t;';
const specJavascript = javascript.split('\n').map(line => line === CUT
  ? '  if (t.length <= max) return t; let out = ""; let units = 0; for (const ch of t) { if (units + ch.length > max) break; out += ch; units += ch.length; } return out;'
  : line).join('\n');
if (specJavascript === javascript) throw new Error('KD swap of the clip line did not match');
const load = async code => import('data:text/javascript;base64,' + Buffer.from(code).toString('base64'));
const api = await load(javascript);
const specApi = await load(specJavascript);

const opt = value => value === undefined ? '~' : hex(value);
function run(a) {
  switch (c.op) {
    case 'C': {
      const policy = c.sites === null ? undefined : { sites: c.sites };
      const web = a.collectWebRecords(c.events, policy);
      const searches = web.searches.map(s => {
        if (Object.keys(s).some(k => !['i', 'q', 'status', 'error'].includes(k))) throw new Error('search field');
        return `${s.i}:${hex(s.q)}:${s.status}:${opt(s.error)}`;
      });
      const sources = web.sources.map(s => {
        if (Object.keys(s).some(k => !['n', 'url', 'host', 'title', 'snippet', 'from', 'open', 'code', 'error', 'alias', 'outOfScope'].includes(k))) throw new Error('source field');
        if (s.alias !== undefined && s.alias.length === 0) throw new Error('empty alias');
        return [s.n, hex(s.url), hex(s.host), opt(s.title), opt(s.snippet), s.from.join('.') || '-', s.open ?? '~',
          s.code ?? '~', opt(s.error), s.alias ? s.alias.map(hex).join('.') : '-', s.outOfScope === true ? 1 : 0].join(':');
      });
      return `S=${searches.join(',') || '-'};R=${sources.join(',') || '-'};T=${web.trimmed ? 1 : 0}`;
    }
    case 'F': {
      const found = a.findSourceByKey(c.sources, c.key);
      return found === undefined ? '~' : String(c.sources.indexOf(found));
    }
    default: throw new Error('op ' + c.op);
  }
}

const cases = JSON.parse(readFileSync(data, 'utf8'));
const lines = [];
let differ = 0;
for (const one of cases) {
  c = one;
  const answer = run(specApi);
  c = one;
  const js = run(api);
  if (js !== answer) differ += 1;
  lines.push(answer);
}
console.log(lines.join('\n'));
if (mode === '--count') console.error(`kd-differ ${differ}`);
