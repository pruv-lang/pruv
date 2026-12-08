// LMAP-UJ output judge. Usage: node judge.mjs <lair copy dir> <cases.json> [--print-cuts]
// Runs the exact Lair lines of src/logic/pane-layout-tree.ts at e462eb0f9 (every line after the two imports; run.py checks
// the cut piece is a run of lines of the copy, LMAP-O form) with the types stripped, twice:
//  - lair: the lines as they are;
//  - spec: the same lines with the growTree `distance` (|ln(w / h / (4/3))|) replaced by max(r, 1/r) (KD-1: SPEC has no f64_ln).
// Per case it prints `<spec answer>\t<lair answer>\t<harness line>`. The ports must equal spec; a case where lair differs from
// spec is the known difference KD-1, every other port difference is unexplained.
// Answers and harness lines are the formats in harness.rs. A tree in a case is nested JSON {t:'l',id} / {t:'s',d,s,a,b}.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [lair, casesPath] = process.argv.slice(2);
const lines = readFileSync(join(lair, 'src/logic/pane-layout-tree.ts'), 'utf8').split('\n');
const first = lines.findIndex(l => l.startsWith('export type SplitDir'));
if (first < 0) throw new Error('judge: cannot find the first cut line');
const piece = lines.slice(first).join('\n');
if (process.argv[4] === '--print-cuts') {
  process.stdout.write(JSON.stringify([piece]));
  process.exit(0);
}

// Host stubs for the two imports: the dock edge list and the pane cap (neither is read by the judged functions).
const prelude = "const DOCK_EDGES = ['left', 'right', 'top', 'bottom'];\nconst PANES_MAX = 16;\n";
const load = src => import('data:text/javascript,' + encodeURIComponent(stripTypeScriptTypes(src)));
const L = await load(prelude + piece);
const OLD = 'const distance = (leaf: { width: number; height: number }) => Math.abs(Math.log(leaf.width / leaf.height / TARGET_PANE_RATIO));';
const NEW = 'const distance = (leaf: { width: number; height: number }) => { const r = leaf.width / leaf.height / TARGET_PANE_RATIO; return r > 1 ? r : 1 / r; };';
if (piece.split(OLD).length !== 2) throw new Error('judge: expected one distance line');
const S = await load(prelude + piece.replace(OLD, NEW));

const hex = s => Buffer.from(s, 'utf8').toString('hex');
const x = s => 'x' + hex(s);
const f64 = new Float64Array(1);
const u64 = new BigUint64Array(f64.buffer);
const bitsOf = n => { f64[0] = n; return u64[0].toString(16).padStart(16, '0'); };
// A float in a case: a number, or one of the strings 'inf' / '-inf' / 'nan' (only clampSizeA and clampRatioMinPx get them).
const num = v => (v === 'inf' ? Infinity : v === '-inf' ? -Infinity : v === 'nan' ? NaN : v);
const fb = v => bitsOf(num(v));
const optb = v => (v === null ? '-' : fb(v));

const build = t => (t.t === 'l' ? { type: 'leaf', paneId: t.id } : { type: 'split', dir: t.d, a: build(t.a), b: build(t.b), sizeA: num(t.s) });
const toks = node => (node.type === 'leaf' ? [`l:${x(node.paneId)}`] : [...toks(node.a), ...toks(node.b), `${node.dir}:${bitsOf(node.sizeA)}`]);
const treeTail = c => (c.tree ? ' T ' + toks(build(c.tree)).join(' ') : ' T');
const edgeCh = e => e[0];
const pathStr = p => (p.length ? p.join('') : '_');
const pathSides = p => p.split('').map(ch => ch); // 'a' | 'b'
const pathArg = p => (p.length ? p : '_');
const box = (w, h) => ({ width: w, height: h });

function answer(m, c) {
  const tree = c.tree ? build(c.tree) : null;
  const t = n => (n === null ? 'N' : toks(n).join(' '));
  switch (c.k) {
    case 'LV': { const r = m.leaves(tree); return r.length ? 'P' + r.map(x).join(',') : 'P_'; }
    case 'CS': return 'F' + bitsOf(m.clampSizeA(num(c.v)));
    case 'NP': return t(m.getNodeAtPath(tree, pathSides(c.path)));
    case 'PL': { const r = m.pathToLeaf(tree, c.id); return r === null ? 'N' : 'Q' + pathStr(r); }
    case 'SS': return t(m.setSizeAtPath(tree, pathSides(c.path), c.v));
    case 'SL': return t(m.splitLeaf(tree, c.id, c.d, c.n));
    case 'RL': return t(m.removeLeaf(tree, c.id));
    case 'SF': { const r = m.siblingFirstLeaf(tree, c.id); return r === null ? 'N' : 'S' + hex(r); }
    case 'SW': return t(m.swapLeaves(tree, c.x, c.y));
    case 'CR': return 'F' + bitsOf(m.clampRatioMinPx(c.d, num(c.ratio), c.total, c.div, c.minA === null ? undefined : c.minA, c.minB === null ? undefined : c.minB));
    case 'SZ': { const r = m.splitSizes(tree); return r.length ? 'Z' + r.map(bitsOf).join(',') : 'Z_'; }
    case 'WS': return t(m.withSplitSizes(tree, c.sizes));
    case 'RN': return t(m.renameLeaf(tree, c.from, c.to));
    case 'ML': return t(m.moveLeaf(tree, c.src, c.tgt, c.e));
    case 'RW': return 'F' + bitsOf(m.treeRequiredWidth(tree, c.gap));
    case 'RH': return 'F' + bitsOf(m.treeRequiredHeight(tree, c.gap));
    case 'EQ': return t(m.equalizeSizes(tree, c.box ? box(c.w, c.h) : undefined, c.gap));
    case 'GT': return t(m.growTree(tree, c.n, box(c.w, c.h), c.gap));
    case 'LF': return m.leavesFitBox(tree, box(c.w, c.h), c.gap) ? 'T' : 'F';
    case 'DF': return m.dockFits(tree, c.src, c.tgt, c.e, c.box ? box(c.w, c.h) : null, c.gap) ? 'T' : 'F';
    case 'DN': return m.dockNewFits(tree, c.tgt, c.e, box(c.w, c.h), c.gap, c.temp) ? 'T' : 'F';
    case 'BP': { const r = m.boxAtPath(tree, pathSides(c.path), box(c.w, c.h), c.gap); return r === null ? 'N' : `B${bitsOf(r.width)},${bitsOf(r.height)}`; }
    case 'FP': return 'S' + hex(m.treeFingerprint(tree));
    case 'LR': return 'S' + hex(m.layoutRev(c.keys, tree));
    default: throw new Error('judge: case kind ' + c.k);
  }
}

function harnessLine(c) {
  const tail = treeTail(c);
  switch (c.k) {
    case 'LV': return 'LV' + tail;
    case 'CS': return `CS ${fb(c.v)}`;
    case 'NP': return `NP ${pathArg(c.path)}` + tail;
    case 'PL': return `PL ${x(c.id)}` + tail;
    case 'SS': return `SS ${pathArg(c.path)} ${fb(c.v)}` + tail;
    case 'SL': return `SL ${x(c.id)} ${c.d} ${x(c.n)}` + tail;
    case 'RL': return `RL ${x(c.id)}` + tail;
    case 'SF': return `SF ${x(c.id)}` + tail;
    case 'SW': return `SW ${x(c.x)} ${x(c.y)}` + tail;
    case 'CR': return `CR ${c.d} ${fb(c.ratio)} ${fb(c.total)} ${fb(c.div)} ${optb(c.minA)} ${optb(c.minB)}`;
    case 'SZ': return 'SZ' + tail;
    case 'WS': return `WS ${c.sizes.length ? c.sizes.map(bitsOf).join(',') : '_'}` + tail;
    case 'RN': return `RN ${x(c.from)} ${x(c.to)}` + tail;
    case 'ML': return `ML ${x(c.src)} ${x(c.tgt)} ${edgeCh(c.e)}` + tail;
    case 'RW': return `RW ${fb(c.gap)}` + tail;
    case 'RH': return `RH ${fb(c.gap)}` + tail;
    case 'EQ': return `EQ ${c.box ? 1 : 0} ${fb(c.box ? c.w : 0)} ${fb(c.box ? c.h : 0)} ${fb(c.gap)}` + tail;
    case 'GT': return `GT ${x(c.n)} ${fb(c.w)} ${fb(c.h)} ${fb(c.gap)}` + tail;
    case 'LF': return `LF ${fb(c.w)} ${fb(c.h)} ${fb(c.gap)}` + tail;
    case 'DF': return `DF ${x(c.src)} ${x(c.tgt)} ${edgeCh(c.e)} ${c.box ? 1 : 0} ${fb(c.box ? c.w : 0)} ${fb(c.box ? c.h : 0)} ${fb(c.gap)}` + tail;
    case 'DN': return `DN ${x(c.tgt)} ${edgeCh(c.e)} ${fb(c.w)} ${fb(c.h)} ${fb(c.gap)} ${x(c.temp)}` + tail;
    case 'BP': return `BP ${pathArg(c.path)} ${fb(c.w)} ${fb(c.h)} ${fb(c.gap)}` + tail;
    case 'FP': return 'FP' + tail;
    case 'LR': {
      // The JSON text of layoutRev is the host's: the same expression the Lair line builds before hashing.
      const tree = c.tree ? build(c.tree) : null;
      const text = JSON.stringify([c.keys, tree ? L.treeFingerprint(tree) : null, tree ? L.splitSizes(tree) : null]);
      return `LR ${x(text)}`;
    }
    default: throw new Error('judge: case kind ' + c.k);
  }
}

const clean = s => typeof s !== 'string' || s === Buffer.from(s, 'utf8').toString('utf8');
const strings = t => (t ? (t.t === 'l' ? [t.id] : [...strings(t.a), ...strings(t.b)]) : []);
const out = [];
for (const c of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  for (const s of [c.id, c.n, c.x, c.y, c.from, c.to, c.src, c.tgt, c.temp, ...(c.keys || []), ...strings(c.tree)]) {
    if (!clean(s)) throw new Error('judge: text is not UTF-8 clean');
  }
  out.push(`${answer(S, c)}\t${answer(L, c)}\t${harnessLine(c)}`);
}
process.stdout.write(out.join('\n') + '\n');
