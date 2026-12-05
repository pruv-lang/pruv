import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [dir, casesPath, ...args] = process.argv.slice(2);
const pinned = {
  "diff": [
    "renderer/md-changes/diff.ts",
    [
      [
        20,
        [
          "const MAX_TOTAL_CHARS = 600_000;"
        ]
      ],
      [
        27,
        [
          "const MAX_LABEL_VERSIONS = 9;"
        ]
      ],
      [
        29,
        [
          "const DIFF_TIMEOUT_MS = 200;"
        ]
      ],
      [
        31,
        [
          "interface Blk { type: string; raw: string; html: string }"
        ]
      ],
      [
        35,
        [
          "export interface Range { fromA: number; toA: number; fromB: number; toB: number }",
          "interface Op { kind: 'same' | 'mod' | 'add' | 'del'; before?: Blk; now?: Blk; beforeIndex: number; nowIndex: number }"
        ]
      ],
      [
        40,
        [
          "interface Encoded { str: string; u2i: number[] }"
        ]
      ],
      [
        43,
        [
          "function encode(items: string[], map: Map<string, string>): Encoded {",
          "  let str = '';",
          "  const u2i: number[] = [];",
          "  for (let i = 0; i < items.length; i++) {",
          "    let ch = map.get(items[i]);",
          "    if (ch === undefined) {",
          "      const n = map.size;",
          "      const cp = n < 6400 ? 0xE000 + n : 0xF0000 + (n - 6400);",
          "      if (cp > 0xFFFFD) throw new Error('too many distinct items');",
          "      ch = String.fromCodePoint(cp);",
          "      map.set(items[i], ch);",
          "    }",
          "    str += ch;",
          "    for (let k = 0; k < ch.length; k++) u2i.push(i);",
          "  }",
          "  u2i.push(items.length);",
          "  return { str, u2i };",
          "}"
        ]
      ],
      [
        62,
        [
          "function ceilItem(e: Encoded, unit: number): number {",
          "  if (unit > 0 && unit < e.u2i.length - 1 && e.u2i[unit - 1] === e.u2i[unit]) return e.u2i[unit] + 1;",
          "  return e.u2i[unit];",
          "}"
        ]
      ],
      [
        68,
        [
          "export function diffItems(a: string[], b: string[]): Range[] {",
          "  const map = new Map<string, string>();",
          "  const ea = encode(a, map);",
          "  const eb = encode(b, map);",
          "  const out: Range[] = [];",
          "  let pa = 0;",
          "  let pb = 0;",
          "  for (const c of diff(ea.str, eb.str, { timeout: DIFF_TIMEOUT_MS })) {",
          "    const fromA = Math.max(ea.u2i[c.fromA], pa);",
          "    const toA = Math.max(ceilItem(ea, c.toA), fromA);",
          "    const fromB = Math.max(eb.u2i[c.fromB], pb);",
          "    const toB = Math.max(ceilItem(eb, c.toB), fromB);",
          "    if (toA === fromA && toB === fromB) continue;",
          "    out.push({ fromA, toA, fromB, toB });",
          "    pa = toA;",
          "    pb = toB;",
          "  }",
          "  return out;",
          "}"
        ]
      ],
      [
        91,
        [
          "const blockKey = (b: Blk) => `${b.raw.trim()}\\u0000${b.html}`;"
        ]
      ],
      [
        93,
        [
          "function compareBlocks(before: Blk[], now: Blk[]): Op[] {",
          "  const ranges = diffItems(before.map(blockKey), now.map(blockKey));",
          "  ranges.push({ fromA: before.length, toA: before.length, fromB: now.length, toB: now.length });",
          "  const ops: Op[] = [];",
          "  let ia = 0;",
          "  let ib = 0;",
          "  for (const r of ranges) {",
          "    while (ia < r.fromA && ib < r.fromB) {",
          "      ops.push({ kind: 'same', before: before[ia], now: now[ib], beforeIndex: ia, nowIndex: ib });",
          "      ia++;",
          "      ib++;",
          "    }",
          "    ia = r.fromA;",
          "    ib = r.fromB;",
          "    // 바뀐 구간: 앞에서부터 종류가 같은 블록을 짝짓고, 건너뛴 이전 블록은 삭제로 둔다.",
          "    let p = ia;",
          "    for (let j = ib; j < r.toB; j++) {",
          "      let q = p;",
          "      while (q < r.toA && before[q].type !== now[j].type) q++;",
          "      if (q < r.toA) {",
          "        for (let k = p; k < q; k++) ops.push({ kind: 'del', before: before[k], beforeIndex: k, nowIndex: -1 });",
          "        ops.push({ kind: 'mod', before: before[q], now: now[j], beforeIndex: q, nowIndex: j });",
          "        p = q + 1;",
          "      } else {",
          "        ops.push({ kind: 'add', now: now[j], beforeIndex: -1, nowIndex: j });",
          "      }",
          "    }",
          "    for (let k = p; k < r.toA; k++) ops.push({ kind: 'del', before: before[k], beforeIndex: k, nowIndex: -1 });",
          "    ia = r.toA;",
          "    ib = r.toB;",
          "  }",
          "  return ops;",
          "}"
        ]
      ],
      [
        128,
        [
          "export function exceedsCompareLimit(before: string, now: string): boolean {",
          "  return before.length + now.length > MAX_TOTAL_CHARS;",
          "}"
        ]
      ],
      [
        368,
        [
          "export function blockLabelIndexes(texts: string[], markdownBlocks: MdBlocksFn): number[] {",
          "  if (texts.length < 2 || texts.length - 1 > MAX_LABEL_VERSIONS) return [];",
          "  if (texts.reduce((n, text) => n + text.length, 0) > MAX_TOTAL_CHARS) return [];",
          "  try {",
          "    const versions = texts.map(text => markdownBlocks(text));",
          "    let labels: number[] = versions[0].map(() => 0);",
          "    for (let v = 1; v < versions.length; v++) {",
          "      const next: number[] = versions[v].map(() => v);",
          "      for (const op of compareBlocks(versions[v - 1], versions[v])) {",
          "        if (op.kind === 'same') next[op.nowIndex] = labels[op.beforeIndex];",
          "      }",
          "      labels = next;",
          "    }",
          "    return labels;",
          "  } catch { return []; }",
          "}"
        ]
      ]
    ]
  ],
  "anchor": [
    "renderer/comment-anchor.ts",
    [
      [
        5,
        [
          "const before = (text: string, at: number) => text.slice(Math.max(0, at - COMMENT_CONTEXT_MAX), at);",
          "const after = (text: string, at: number) => text.slice(at, at + COMMENT_CONTEXT_MAX);"
        ]
      ],
      [
        9,
        [
          "function matches(text: string, quote: string, prefix: string, suffix: string): number[] {",
          "  const found: number[] = [];",
          "  if (!quote) return found;",
          "  for (let at = text.indexOf(quote); at >= 0; at = text.indexOf(quote, at + 1)) {",
          "    if (before(text, at) === prefix || after(text, at + quote.length) === suffix) found.push(at);",
          "  }",
          "  return found;",
          "}"
        ]
      ],
      [
        19,
        [
          "export function messageAnchorOf(text: string, start: number, end: number): MessageCommentAnchor | null {",
          "  const from = Math.max(0, Math.min(start, end, text.length));",
          "  const to = Math.min(text.length, Math.max(start, end), from + COMMENT_QUOTE_MAX);",
          "  const quote = text.slice(from, to);",
          "  if (!quote.trim()) return null;",
          "  return { quote, prefix: before(text, from), suffix: after(text, to) };",
          "}"
        ]
      ],
      [
        28,
        [
          "export function findMessageAnchor(text: string, anchor: MessageCommentAnchor): { start: number; end: number } | null {",
          "  const [first] = matches(text, anchor.quote, anchor.prefix, anchor.suffix);",
          "  return first === undefined ? null : { start: first, end: first + anchor.quote.length };",
          "}"
        ]
      ],
      [
        33,
        [
          "const lineAt = (text: string, pos: number) => {",
          "  let line = 1;",
          "  for (let at = text.indexOf('\\n'); at >= 0 && at < pos; at = text.indexOf('\\n', at + 1)) line++;",
          "  return line;",
          "};"
        ]
      ],
      [
        43,
        [
          "export function documentAnchorOf(text: string, start: number, end: number, version: string | null, bufferVersion?: number): DocumentCommentAnchor | null {",
          "  const from = Math.max(0, Math.min(start, end, text.length));",
          "  const to = Math.min(text.length, Math.max(start, end), from + COMMENT_QUOTE_MAX);",
          "  const quote = text.slice(from, to);",
          "  if (!quote.trim()) return null;",
          "  return { version, ...(bufferVersion === undefined ? {} : { bufferVersion }), from, to, quote, prefix: before(text, from), suffix: after(text, to), line: lineAt(text, from) };",
          "}"
        ]
      ],
      [
        52,
        [
          "export function findDocumentAnchor(text: string, anchor: DocumentCommentAnchor): { from: number; to: number } | null {",
          "  const spots = matches(text, anchor.quote, anchor.prefix, anchor.suffix);",
          "  if (!spots.length) return null;",
          "  const best = spots.reduce((near, spot) => (Math.abs(spot - anchor.from) < Math.abs(near - anchor.from) ? spot : near));",
          "  return { from: best, to: best + anchor.quote.length };",
          "}"
        ]
      ]
    ]
  ],
  "shared": [
    "shared/comments-types.ts",
    [
      [
        8,
        [
          "export const COMMENT_QUOTE_MAX = 500;",
          "/** 인용 앞뒤 문맥 글자 수(K14·K15) */",
          "export const COMMENT_CONTEXT_MAX = 32;"
        ]
      ]
    ]
  ]
};
function extract([path, sections]) {
  const source = readFileSync(join(dir, 'src', path), 'utf8').split('\n');
  return sections.map(([first, lines]) => lines.map((line, i) => {
    assert.equal(source[first+i-1], line, `${path}:${first+i}`);
    return source[first+i-1];
  }).join('\n'));
}
const diffParts = extract(pinned.diff);
const originalEncode = diffParts[6];
let queued = [];
function diff(a, b) {
  const ranges = queued.shift();
  assert(ranges);
  return ranges.map(([fromA,toA,fromB,toB]) => {
    assert(0 <= fromA && fromA <= toA && toA <= a.length);
    assert(0 <= fromB && fromB <= toB && toB <= b.length);
    return {fromA,toA,fromB,toB};
  });
}
function seed(items, map) {
  for (const key of items) {
    if (map.has(key)) continue;
    // Fixture keys start with their desired width. CodeMirror is stubbed,
    // so only the key's width and the exact encoder's table construction matter.
    const id = map.size;
    map.set(key, String.fromCodePoint(key[0] === '2' ? 0xf0000+id : 0xe000+id));
  }
}
diffParts[6] = 'const encode = (() => {\n' + originalEncode
  + '\nreturn (items, map) => { seed(items, map); return encode(items, map); }; })();';
const raw = [...extract(pinned.shared), ...diffParts, ...extract(pinned.anchor)];
const js = stripTypeScriptTypes(raw.join('\n').replace(/^export /gm, ''));
if (args[0] === '--wire') writeFileSync(join(dir, 'mddiff-oracle.ts'), raw.join('\n'));
const ts = new Function('diff', 'seed', js + '\nreturn { encode, blockKey, diffItems, compareBlocks, exceedsCompareLimit, blockLabelIndexes, messageAnchorOf, documentAnchorOf, findMessageAnchor, findDocumentAnchor };')(diff, seed);

const blocks = v => v.map(([type,width], i) => ({ type, raw: width+'_'+i, html: '' }));
const flatten = xs => xs.flat();
const array = xs => [xs.length, ...xs];
const str = s => Buffer.from(s).toString('hex') || '-';
const ends = lists => { let end = 0; return lists.map(list => end += list.length); };
const enc = v => ts.encode(v.map(ts.blockKey), new Map()).u2i;
const columns = rs => [0,1,2,3].map(i => rs.map(r => r[i]));
const ops = rows => flatten(rows.map(r => [['same','mod','add','del'].indexOf(r.kind),r.beforeIndex,r.nowIndex]));
const ranges = rows => flatten(rows.map(r => [r.fromA,r.toA,r.fromB,r.toB]));
const bytes = (text, unit) => Buffer.byteLength(text.slice(0,unit));
const floor = (text,i) => i > 0 && i < text.length && text.charCodeAt(i) >= 0xdc00 && text.charCodeAt(i) <= 0xdfff ? i-1 : i;
const ceil = (text,i) => floor(text,i) === i ? i : i+1;
const context = (text,from,to) => ({
  prefix: text.slice(ceil(text, Math.max(0,from-32)), from),
  suffix: text.slice(to, floor(text, Math.min(text.length,to+32))),
});
const asSpan = (text, anchor, doc) => {
  if (!anchor) return null;
  const {from,to,prefix,suffix,line} = anchor;
  return [bytes(text,from),bytes(text,to),bytes(text,from-prefix.length),
    bytes(text,to+suffix.length),...(doc ? [from,to,line] : [])];
};
function select(text, start, end, contextRule, floorRule, negativeRule) {
  let from = Math.max(0, Math.min(start,end,text.length));
  if (floorRule) from = floor(text,from);
  let to = Math.min(text.length, Math.max(start,end,negativeRule ? 0 : -Infinity),from+500);
  if (floorRule) to = floor(text,to);
  const quote = text.slice(from,to);
  if (!quote.trim()) return null;
  return {from,to,quote, ...(contextRule ? context(text,from,to) : {
    prefix: text.slice(Math.max(0,from-32),from), suffix: text.slice(to,to+32),
  }), line: text.slice(0,from).split('\n').length};
}
function find(text, quote, prefix, suffix, near) {
  if (!quote) return null;
  let best = null;
  for (let at = text.indexOf(quote); at >= 0; at = text.indexOf(quote,at+1)) {
    const ctx = context(text,at,at+quote.length);
    if (prefix !== ctx.prefix && suffix !== ctx.suffix) continue;
    if (near === undefined) return [at,at+quote.length];
    if (best === null || Math.abs(at-near) < Math.abs(best-near)) best = at;
  }
  return best === null ? null : [best,best+quote.length];
}
const same = (a,b) => JSON.stringify(a) === JSON.stringify(b);
function fixture([kind,...p]) {
  if (kind === 'ranges' || kind === 'compare') {
    const [a,b,rs] = p.map((p,i) => i < 2 ? blocks(p) : p);
    queued = [rs];
    const inputs = [...columns(rs),enc(a),enc(b)];
    const result = kind === 'ranges' ? ranges(ts.diffItems(a.map(x=>x.raw),b.map(x=>x.raw))) : ops(ts.compareBlocks(a,b));
    if (kind === 'compare') inputs.unshift(a.map(b=>b.type),b.map(b=>b.type));
    assert.equal(queued.length,0);
    return [[kind,...inputs.flatMap(array)], result, []];
  }
  if (kind === 'label') {
    const [texts,versions,rs] = p;
    const vv = versions.map(blocks);
    const types = vv.map(v=>v.map(b=>b.type));
    const aa = vv.slice(0,-1).map(enc);
    const bb = vv.slice(1).map(enc);
    queued = rs.slice();
    let v = 0;
    const result = ts.blockLabelIndexes(texts, () => vv[v++]);
    assert.equal(queued.length, v ? 0 : rs.length);
    const input = [flatten(types),ends(types), ...columns(flatten(rs)), ends(rs), flatten(aa),ends(aa),flatten(bb),ends(bb)];
    return [[kind,...array(texts.map(str)),...input.flatMap(array)], result, []];
  }
  if (kind === 'limit') return [[kind,...p.map(str)],ts.exceedsCompareLimit(...p),[]];
  if (kind === 'message' || kind === 'document') {
    const [text,start,end] = p;
    const doc = kind === 'document';
    const message = ts.messageAnchorOf(text,start,end);
    const original = ts.documentAnchorOf(text,start,end,null);
    const view = a => doc || !a ? a && {
      from:a.from,to:a.to,quote:a.quote,prefix:a.prefix,suffix:a.suffix,line:a.line,
    } : {quote:a.quote,prefix:a.prefix,suffix:a.suffix};
    assert.deepEqual(message, original && {quote:original.quote,prefix:original.prefix,suffix:original.suffix});
    const variants = [[false,false,true,'KD-3'],[false,true,true,'KD-2'],[true,true,true,'KD-1']];
    let prev = view(original);
    const kd = [];
    let current;
    for (const [ctx,cut,negative,rule] of variants) {
      current = select(text,start,end,ctx,cut,negative);
      if (!same(prev,view(current))) kd.push(rule);
      prev = view(current);
    }
    return [[kind,str(text),start,end],asSpan(text,current,doc),same(view(current),view(original)) ? [] : kd];
  }
  const [text,quote,prefix,suffix,near] = p;
  const anchor = {quote,prefix,suffix,from:near};
  const original = kind === 'find_message' ? ts.findMessageAnchor(text,anchor) : ts.findDocumentAnchor(text,anchor);
  const got = original && [original.start ?? original.from,original.end ?? original.to];
  const result = find(...p);
  return [[kind,...p.slice(0,4).map(str),...p.slice(4)],result,same(got,result) ? [] : ['KD-1']];
}

const cases = JSON.parse(readFileSync(casesPath,'utf8')).map(fixture);
if (args[0] === '--wire') writeFileSync(args[1],cases.map(([wire])=>wire.join(' ')).join('\n')+'\n');
else {
  const reports = args.map(path => {
    const output = readFileSync(path, 'utf8').trimEnd().split('\n').map(JSON.parse);
    assert.equal(output.length,cases.length,path);
    const known = {};
    let differences = 0;
    const examples = [];
    cases.forEach(([wire,expected,kd],i) => {
      if (!same(output[i],expected)) {
        differences++;
        if (examples.length < 8) examples.push({i,kind:wire[0],expected,got:output[i]});
      } else for (const rule of kd) known[rule] = (known[rule] ?? 0) + 1;
    });
    return {differences,known,examples};
  });
  console.log(JSON.stringify(reports));
}
