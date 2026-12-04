// LMAP-BD output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case.
// run.py's lair copy holds lair.ts: a prelude (a `RegExp` stand-in that keeps the source text it is built from, and
// `WireError` / `wire` stand-ins that keep the wire key), then the exact source lines of src/backend/project-files.ts at
// 7afd7290 (asserted line by line), then one export line; and spec.ts, lair.ts with the port's rules (README KD-1
// ASCII `trim()`, KD-3 a surrogate pair cut by clipLine's slice is left out). Node strips the types and runs the lines.
// Regex literals inside the lines (`/[\\\]^]/g`, ...) are real regexes; only `new RegExp(...)` meets the stand-in, so
// globRegexes and replaceMatcher give their source text as written (no `.source` re-escaping, no compile).
// Encodings (harness.rs prints the same): text hex UTF-8 (`-` empty, a lone surrogate becomes EF BF BD), lists
// `<count>|<items ,-joined>`.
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
const list = a => `${a.length}|${a.map(hex).join(',')}`;
const code = f => { try { f(); return 0; } catch (e) { if (!(e instanceof Error) || !e.key) throw e; return e.key.endsWith('pathInvalid') ? 1 : 2; } };

function one(m, c) {
  switch (c.p) {
    case 'T': return String(m.LINE_TEXT);
    case 'L': return list(m.splitGlobList(textOf(c.text)));
    case 'S': return hex(m.globSource(textOf(c.text)));
    case 'R': {
      const r = m.globRegexes(textOf(c.text));
      return r.length === 0 ? '0' : `${r.length}|${r.map(x => hex(x.src)).join('|')}`;
    }
    case 'N': { const r = m.splitLines(textOf(c.text)); return `${list(r.lines)}/${list(r.seps)}`; }
    case 'Q': return hex(m.replaceMatcher(textOf(c.text), false, !!c.cs).src);
    case 'E': {
      const line = textOf(c.line);
      const found = [textOf(c.matched), ...c.groups.map((g, k) => c.has[k] ? unhex(g) : undefined)];
      found.index = c.uindex;
      found.input = line;
      found.groups = c.hasNamed ? Object.assign(Object.create(null), Object.fromEntries(c.names.map((n, k) => [unhex(n), c.namedHas[k] ? unhex(c.named[k]) : undefined]))) : undefined;
      return hex(m.expandReplacement(textOf(c.rep), found, line));
    }
    case 'C': { const r = m.clipLine(textOf(c.line), c.start, c.end); return `${r.offset}|${hex(r.lineText)}`; }
    case 'K': return String(1 - code(() => m.checkName(textOf(c.text))) / 2);
    case 'W': {
      let parts = [];
      const k = code(() => { parts = m.writeParts(textOf(c.text)); });
      return `${k}/${list(k === 0 ? parts : [])}`;
    }
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
for (const c of cases) process.stdout.write(`${one(ts, c)}\t${one(spec, c)}\n`);
