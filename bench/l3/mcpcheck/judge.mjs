// LMAP-AEB output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case on stdout.
// run.py's lair copy holds lair.ts (PRELUDE, then the exact source lines at fc7754176, verified by range SHA-256: src/shared/
// mcp-field-rules.ts lines 2-4 and src/backend/mcp-registry.ts pieces, then one export line for the private fns) and
// spec.ts, which is lair.ts with the port's rules (README KD-1 ASCII `\s`, KD-2 ASCII `toLowerCase()`, KD-3 a cut
// surrogate pair is left out). Node strips the types and runs the lines as written.
// Encodings (harness.rs prints the same): `R` -> `<env>,<header>,<forbidden>`; `K`/`O` -> the key hex; `S`/`T` ->
// `<count>|<hex ,-joined>`; `L` -> slug problem code (0 none, format 1, doubleUnderscore 2, edgeUnderscore 3, reserved
// 4); `N` -> `<code>|<shown name hex>` (0 none, badHeaderName 1, forbiddenHeader 2, badEnvName 3); `B` -> labelSlug's
// base hex, '' when it drew the random fallback; `V` -> `<verdict>,<changed>` (allow 0, ask 1, deny 2, hidden 3, ask
// with writeConfirm 4). A lone surrogate becomes EF BF BD once encoded.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('lair.ts');
const spec = await load('spec.ts');

const unhex = h => h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8');
const hex = s => Buffer.from(s, 'utf8').toString('hex') || '-';
// chunks `<hex>*<count>` joined by `,` (harness.rs text_of)
const textOf = t => t === '-' ? '' : t.split(',').map(c => { const [h, k] = c.split('*'); return unhex(h).repeat(Number(k)); }).join('');
const list = r => `${r.length}|${r.map(hex).join(',')}`;
const SLUG = ['wireMcp.slug.format', 'wireMcp.slug.doubleUnderscore', 'wireMcp.slug.edgeUnderscore', 'wireMcp.slug.reserved'];
const FIELD = ['wireMcp.field.badHeaderName', 'wireMcp.field.forbiddenHeader', 'wireMcp.field.badEnvName'];
const POLICY = ['allow', 'ask', 'deny'];
// the annotations value by case code: absent, null, an array, {}, readOnlyHint true / 'true' / 1, a string
const ANN = [undefined, null, [], {}, { readOnlyHint: true }, { readOnlyHint: 'true' }, { readOnlyHint: 1 }, 'readOnly'];
// McpField list from `[name hex, secret]` pairs (a plain field carries a value, as readFields keeps it)
const fields = f => f.map(([name, secret]) => ({ name: unhex(name), secret: !!secret, ...(secret ? {} : { value: 'v' }) }));

function one(m, c) {
  switch (c.p) {
    case 'R': {
      const n = textOf(c.name);
      return [m.ENV_NAME.test(n), m.HEADER_NAME.test(n), m.FORBIDDEN_HEADERS.has(n.toLowerCase())].map(Number).join(',');
    }
    case 'K': return hex(m.mcpSecretKey(textOf(c.id), ['env', 'header'][c.kind], textOf(c.name)));
    case 'O': return hex(m.mcpOAuthSecretKey(textOf(c.id), ['token', 'client', 'client-secret'][c.part]));
    case 'S': return list(m.mcpSecretKeysOf({ id: textOf(c.id), env: fields(c.env), headers: fields(c.headers) }));
    case 'L': {
      const r = m.slugProblem(textOf(c.slug));
      return String(r === undefined ? 0 : SLUG.indexOf(r.i18n.key) + 1);
    }
    case 'N': {
      const r = m.fieldNameProblem(textOf(c.name), !!c.header);
      return r === undefined ? '0|-' : `${FIELD.indexOf(r.i18n.key) + 1}|${hex(r.i18n.params.name)}`;
    }
    case 'B': {
      const r = m.labelSlug(textOf(c.label));
      return hex(r === m.RANDOM_FALLBACK ? '' : r);
    }
    case 'V': {
      const name = textOf(c.name);
      const tools = c.hasRule ? { [name]: { policy: POLICY[c.rp], ...(c.rfp === null ? {} : { fingerprint: textOf(c.rfp) }) } } : {};
      const server = { tools, defaultPolicy: POLICY[c.dp], ...(c.cw ? { confirmWrites: true } : {}) };
      const raw = {};
      if (c.nm === 0) raw.name = name; else if (c.nm === 1) raw.name = 7;
      if (c.ann) raw.annotations = ANN[c.ann];
      m.setFingerprint(textOf(c.fp));
      const r = m.judgeMcpTool(server, raw);
      const v = r.verdict === 'ask' && r.writeConfirm === true ? 4 : ['allow', 'ask', 'deny', 'hidden'].indexOf(r.verdict);
      return `${v},${r.changed === true ? 1 : 0}`;
    }
    case 'T': return list(m.codexTableNames(textOf(c.text)));
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
for (const c of cases) process.stdout.write(`${one(ts, c)}\t${one(spec, c)}\n`);
