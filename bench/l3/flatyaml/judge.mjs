// LMAP-BF output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<kd1>\t<kd12>\t<spec>` line
// per case. run.py's lair copy holds lair.ts (the judged line ranges of src/backend/migrate/other-tool-rules.ts at
// 7afd7290, each asserted by number and sha256, plus one appended line exporting the private pieces), kd1.ts (README KD-1: `trim()`,
// `trimStart()` and `\s` of ASCII white space only), kd12.ts (kd1.ts and KD-2: ASCII `toLowerCase()`) and spec.ts
// (kd12.ts and KD-3: `values` has no prototype, so `__proto__` is a plain key). Node strips the types and runs the lines
// as written.
// Encodings (harness.rs prints the same): text is hex (`-` for empty), lists are hex `,`-joined (empty list: nothing);
// a front is `B<broken>` then `;<hex key>=T<hex text>` or `;<hex key>=L<items>` per key in insertion order;
// `L` -> `<hex path>:<shape code>` x30 `,`-joined, `|DETAIL_LIMIT|names|prefixes|fragments|dir prefixes`;
// `P` -> 0/1; `Y` -> the front; `S` -> `N|<hex body>` or `F<front>|<hex body>`; `A` -> the list;
// `V` -> `<textOf>|<listOf>|<flagOf 0/1>|<detailOf, U for undefined>`; `C` -> `<splitInline>|<stripComment>|<scalar>`.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const mods = [await load('lair.ts'), await load('kd1.ts'), await load('kd12.ts'), await load('spec.ts')];

const unhex = h => h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8');
const hex = s => Buffer.from(s, 'utf8').toString('hex') || '-';
// chunks `<hex>*<count>` joined by `,` (harness.rs text_of)
const textOf = t => t === '-' ? '' : t.split(',').map(c => { const [h, k] = c.split('*'); return unhex(h).repeat(Number(k)); }).join('');
const list = v => v.map(hex).join(',');
const SHAPES = ['file', 'tree', 'file-or-tree', 'mode-tree', 'mode-file', 'aider'];
const fail = (why, c) => { throw new Error(why + ': ' + JSON.stringify(c).slice(0, 300)); };

function front(f, c) {
  if (typeof f.broken !== 'boolean') fail('broken is not a boolean', c);
  let out = `B${f.broken ? 1 : 0}`;
  for (const k of Object.keys(f.values)) {
    const v = f.values[k];
    if (typeof v === 'string') out += `;${hex(k)}=T${hex(v)}`;
    else if (Array.isArray(v) && v.every(x => typeof x === 'string')) out += `;${hex(k)}=L${list(v)}`;
    else fail('bad front value', c);
  }
  return out;
}

function value(c) {
  return c.kind < 0 ? undefined : c.kind === 0 ? textOf(c.text) : c.items.map(textOf);
}

function one(m, c) {
  switch (c.p) {
    case 'L': {
      const rows = m.RULE_PLACES.map(p => `${hex(p.path)}:${SHAPES.indexOf(p.shape)}`).join(',');
      return [rows, m.DETAIL_LIMIT, list([...m.RULE_FILE_NAMES]), list(m.RULE_FILE_PREFIXES), list(m.RULE_DIR_FRAGMENTS),
        list(m.RULE_DIR_PREFIXES)].join('|');
    }
    case 'P': return m.pointsAtToolRule(textOf(c.text)) ? '1' : '0';
    case 'Y': return front(m.parseFlatYaml(textOf(c.text)), c);
    case 'S': {
      const r = m.splitFrontmatter(textOf(c.text));
      if (typeof r.body !== 'string') fail('body is not a string', c);
      return ('front' in r ? 'F' + front(r.front, c) : 'N') + '|' + hex(r.body);
    }
    case 'A': return list(m.aiderReads(textOf(c.text)));
    case 'V': {
      const v = value(c);
      const d = m.detailOf(v);
      if (d === '') fail('detailOf gave an empty text', c);
      return [hex(m.textOf(v)), list(m.listOf(v)), m.flagOf(v) ? '1' : '0', d === undefined ? 'U' : hex(d)].join('|');
    }
    case 'C': {
      const t = textOf(c.text);
      return [list(m.splitInline(t)), hex(m.stripComment(t)), hex(m.scalar(t))].join('|');
    }
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
for (const c of cases) process.stdout.write(mods.map(m => one(m, c)).join('\t') + '\n');
