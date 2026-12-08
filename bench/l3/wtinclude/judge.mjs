// LMAP-UU output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<expected>\t<case line>` per case on stdout.
// The copy's wt.ts is built by run.py (assemble.py) from the exact lines of src/backend/worktrees.ts and git-changes.ts at the pinned
// commit (LMAP-O form). The cases are abstract values; this judge runs the real Lair functions on them (git, lstat and the hashes
// are table stubs) and writes the case line the harness reads. A text is `x<hex of UTF-8>`, a flag 0 / 1.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const S = await import(pathToFileURL(join(lair, 'wt.ts')).href);
const env = S.env;

const hx = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const b = v => (v ? 1 : 0);
const list = a => (a.length ? a.join(',') : '_');

const SKIP = { '하위 저장소라 뺌': 'N', '링크라 뺌': 'L', '일반 파일이 아니라 뺌': 'F', '읽을 수 없어 뺌': 'U' };
const OVER = { overCandidates: 'C', overFiles: 'F', overBytes: 'B' };

async function include(c) {
  S.setLimits(c.candLimit, c.fileLimit, c.byteLimit, 500);
  const by = new Map(c.cands.map(x => [x.path, x]));
  env.lstat = p => {
    if (p === '/src/.worktreeinclude') return { isFile: () => true, size: 10 };
    const x = by.get(p.slice('/src/'.length));
    return { isFile: () => x.file, size: x.size };
  };
  env.link = abs => {
    const x = by.get(abs.slice('/src/'.length));
    if (!x.readable) throw new Error('unreadable');
    return x.link;
  };
  env.git = args => {
    if (args.some(a => a.startsWith('--exclude-from='))) {
      return { code: c.killed ? -1 : 0, timedOut: false, out: c.cands.map(x => x.path).join('\0') + (c.cands.length ? '\0' : '') };
    }
    const chunk = args.slice(args.indexOf('--') + 1);
    return { code: 0, timedOut: false, out: chunk.filter(p => by.get(p).ignored).map(p => p + '\0').join('') };
  };
  if (!c.haspat) env.lstat = () => { throw new Error('none'); };
  const approval = c.approval === '-' ? undefined : { hash: c.approval === 'S' ? 'HASH' : 'other' };
  const r = await S.includePreview('/src', approval);
  const files = list(r.files.map(f => `${hx(f.path)}:${f.size}`));
  const skipped = list(r.skipped.map(s => `${hx(s.path)}:${SKIP[s.reason]}`));
  let over = '-';
  if (r.overLimit) {
    const args = Object.entries(r.overLimitI18n.args).map(([k, v]) => `${k}=${v}`).join(';');
    over = `${OVER[r.overLimitI18n.key.split('.').pop()]}:${hx(r.overLimit)}:${hx(args)}`;
  }
  const cands = c.cands.length ? c.cands.map(x => `${hx(x.path)}:${b(x.ignored)}:${b(x.link)}:${b(x.file)}:${b(x.readable)}:${x.size}`).join('|') : '-';
  return [`${files}|${skipped}|${r.bytes}|${over}|${b(r.approved)}${b(r.changed)}`,
    `P ${b(c.haspat)} ${b(c.killed)} ${c.candLimit} ${c.fileLimit} ${c.byteLimit} ${c.approval} ${cands}`];
}

async function changes(c) {
  S.setLimits(5000, 1000, 1 << 30, c.limit);
  env.git = args => (args.includes('--name-status') ? { code: 0, out: c.names } : { code: c.statsok ? 0 : 1, out: c.stats });
  const r = await S.baseChanges({ dir: '/d' });
  const num = v => (v === undefined ? '-' : String(v));
  const ents = list(r.entries.map(e => `${hx(e.path)},${e.kind[0]},${num(e.added)},${num(e.removed)},${b(e.binary === true)}`));
  return [`${r.dropped}|${ents}`, `B ${hx(c.names)} ${hx(c.stats)} ${b(c.statsok)} ${c.limit}`];
}

async function file(c) {
  const calls = [];
  env.git = args => ({ code: c.code, out: c.out });
  env.blob = rev => {
    const side = rev[0] === 'm' ? 'B' : 'A';
    calls.push(side);
    const src = side === 'B' ? c.bsrc : c.asrc;
    if (src === '-') return { text: 'body' };
    return { reason: src === 'T' ? 'too large' : 'not text', reasonI18n: { key: src } };
  };
  let ans;
  try {
    const r = await S.baseFile({ dir: '/d' }, c.path);
    ans = `V:${r.kind[0]}:${calls.join('') || '-'}:${r.viewable ? '-' : r.reasonI18n.key}`;
  } catch (e) {
    const key = e.wireText.key.split('.').pop();
    ans = key === 'filePathInvalid' ? 'E1' : key === 'notChangedFromBase' ? 'E2' : 'E?' + key;
  }
  return [ans, `F ${hx(c.path)} ${c.code} ${hx(c.out)} ${c.bsrc} ${c.asrc}`];
}

function undo(c) {
  const r = S.undoOutside(c.changed.map(p => ({ path: p })), new Set(c.planned));
  const ans = r === null ? '-' : `${hx(r.whyI18n({ reason: '', reasonEn: '' }).args.files)}:${hx(r.why)}`;
  return [ans, `U ${list(c.changed.map(hx))} ${list(c.planned.map(hx))}`];
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const out = [];
for (const c of cases) {
  const r = c.k === 'P' ? await include(c) : c.k === 'B' ? await changes(c) : c.k === 'F' ? await file(c) : undo(c);
  out.push(r.join('\t'));
}
process.stdout.write(out.join('\n') + '\n');
