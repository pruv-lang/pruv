// LMAP-UD output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>\t<row>\t<extra>` line per case.
// run.py's lair copy holds Lair 5144fa1c7 src/documents/chunker.ts and search.ts as written (chunker_ts.ts / search_ts.ts),
// their spec variants (chunker_spec.ts: ASCII trim; search_spec.ts: Map terms and a host tokenizer), and archive_ts.ts: the exact
// source lines of archive.ts (the chunk row layout of writeArchive, the range filter of readChunks, `under`, the ended roots,
// dropArchiveCaches and evict) each in a small wrapper with fake fs. See README.md for the known differences (KD-1..KD-3).
// Texts are `x` + UTF-8 hex, lists comma-joined or `_`, scores are IEEE bits.
//   R chunk_rows -> n,chars,o,b,ocr;...        P read_span -> first:start:end:rows      E root_ended -> 0/1
//   D drop_caches -> tables|indexes            V evict_plan -> stale|evicted            G/C/J drafts -> k:from:to:hex;...
//   B build_index -> count|total|avgbits|lens|term=cell.tf,...;...                      Q query -> dfs|cell=bits,...  (+ idf bits)
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';
import { readFileSync } from 'node:fs';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const arc = await load('archive_ts.ts');
const chunkTs = await load('chunker_ts.ts');
const chunkSpec = await load('chunker_spec.ts');
const searchTs = await load('search_ts.ts');
const searchSpec = await load('search_spec.ts');
const cases = JSON.parse(readFileSync(casesPath, 'utf8'));

const hx = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const lst = xs => (xs.length ? xs.join(',') : '_');
const b = x => (x ? '1' : '0');
const view = new DataView(new ArrayBuffer(8));
const bits = f => { view.setFloat64(0, f); return view.getBigUint64(0).toString(16).padStart(16, '0'); };
const KIND = { page: 'p', lines: 'l', block: 'b', image: 'i' };
const sepOf = n => (n === 92 ? '\\' : '/');
const draftRow = d => `${KIND[d.loc.kind]}:${d.loc.kind === 'page' ? d.loc.page : d.loc.from ?? 0}:${d.loc.kind === 'page' ? d.loc.page : d.loc.to ?? 0}:${hx(d.text)}`;
const drafts = ds => (ds.length ? ds.map(draftRow).join(';') : '_');
const joinTokens = ts => ts.join('\u0001');

function buildRow(m, docs) {
  const idx = m.buildIndex(docs.map(joinTokens));
  const lens = idx.lens;
  const entries = idx.terms instanceof Map ? [...idx.terms] : Object.entries(idx.terms);
  const terms = entries.map(([t, l]) => {
    const posts = [];
    for (let k = 0; k < l.length; k += 2) posts.push(`${l[k]}.${l[k + 1]}`);
    return `${hx(t)}=${posts.join(',')}`;
  });
  return { idx, row: `${idx.count}|${lens.reduce((a, c) => a + c, 0)}|${bits(idx.avg)}|${lst(lens.map(String))}|${terms.length ? terms.join(';') : '_'}` };
}

function queryRow(m, docs, query, spec) {
  const { idx } = buildRow(m, docs);
  const dfs = [];
  for (const token of new Set(query)) {
    const list = spec ? idx.terms.get(token) : idx.terms[token];
    if (!list) continue;
    dfs.push(String(list.length / 2));
  }
  const idfs = [];
  const log = Math.log;
  Math.log = x => { const r = log(x); idfs.push(r); return r; };
  let scores;
  try { scores = m.scoreIndex(idx, joinTokens(query)); } finally { Math.log = log; }
  const cells = [...scores].map(([cell, score]) => `${cell}=${bits(score)}`);
  return { row: `${lst(dfs)}|${lst(cells)}`, idfs: idfs.map(bits) };
}

async function runCase(c, spec) {
  const chunk = spec ? chunkSpec : chunkTs;
  const search = spec ? searchSpec : searchTs;
  switch (c.k) {
    case 'R': {
      const rows = arc.rowsBlock(c.chunks);
      return { row: rows.length ? rows.map(r => `${r.n},${r.chars},${r.o},${r.b},${b(r.ocr)}`).join(';') : '_' };
    }
    case 'P': {
      const r = await arc.spanBlock(c.table, c.from, c.to);
      if (Array.isArray(r)) return { row: '0:0:0:_' };
      const at = r.rows.map(x => c.table.indexOf(x));
      return { row: `${at[0]}:${r.first.o}:${r.first.o + r.len}:${lst(at.map(String))}` };
    }
    case 'E': return { row: b(arc.rootRun(c.roots, c.path, sepOf(c.sep))) };
    case 'D': {
      const r = arc.dropRun(c.tables, c.indexes, c.root, sepOf(c.sep));
      return { row: `${lst(r.tables.map(String))}|${lst(r.indexes.map(String))}` };
    }
    case 'V': {
      const r = await arc.evictRun(c);
      const at = new Map(c.entries.map((e, i) => [e.name, i]));
      const counted = e => e.isDir && /^[0-9a-f]{64}$/.test(e.name) && e.hasMeta;
      const stale = r.removed.filter(n => !counted(c.entries[at.get(n)])).map(n => String(at.get(n)));
      const evicted = r.removed.filter(n => counted(c.entries[at.get(n)])).map(n => String(at.get(n)));
      if (r.count !== evicted.length) throw new Error('evict count');
      return { row: `${lst(stale)}|${lst(evicted)}` };
    }
    case 'G': return { row: drafts(c.block ? chunk.chunkBlocks(c.items, c.max) : chunk.chunkLines(c.items.map(i => i.text), c.max)) };
    case 'C': return { row: drafts(chunk.chunkPage(c.page, c.text, c.max)) };
    case 'J': return { row: drafts(chunk.chunkImage(c.text, c.max)) };
    case 'B': return { row: buildRow(search, c.docs).row };
    case 'Q': return queryRow(search, c.docs, c.query, spec);
    default: throw new Error('kind ' + c.k);
  }
}

const out = [];
for (const c of cases) {
  const a = await runCase(c, false);
  const s = await runCase(c, true);
  let row = '';
  if (a.row !== s.row) row = c.kd1 ? 'KD-1' : c.kd2 ? 'KD-2' : c.kd3 ? 'KD-3' : 'UNEXPLAINED';
  out.push([a.row, s.row, row, (s.idfs ?? []).join(',')].join('\t'));
}
process.stdout.write(out.join('\n') + '\n');
