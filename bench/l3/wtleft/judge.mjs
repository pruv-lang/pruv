// LMAP-UQ output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<expected>\t<case line>` per case on stdout.
// The copy's wt.ts is built by run.py (assemble.py) from the exact lines of src/backend/worktrees.ts at the pinned commit
// (LMAP-O form). The cases are abstract values; this judge runs the real Lair lines on them and writes the case line the
// harness reads. A text is `x<hex of UTF-8>`, an absent option `-`. KD-1: a JS slice may leave a lone high surrogate; the
// judge strips it and counts it (hand and Pruv drop the whole char).
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const wt = await import(pathToFileURL(join(lair, 'wt.ts')).href);

const hx = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const ox = s => (typeof s === 'string' ? hx(s) : '-');
let kd1 = 0;
const lone = /[\ud800-\udbff](?![\udc00-\udfff])/g;
const strip = s => (typeof s === 'string' ? s.replace(lone, () => { kd1++; return ''; }) : s);
const num = v => (v === undefined || v === null ? '-' : String(v));

const KEY = { 'wireWork.worktree.copyStartedCounts': 'S', 'wireWork.worktree.copyStarted': 'N' };
const NOTICE = ['started', 'startedWithNotes', 'startedAuto', 'startedAutoWithNotes', 'startedAutoUntitled', 'startedAutoUntitledWithNotes'];
const INCLUDE = { includeCopied: 'C', includeCopiedExisting: 'E', includeCopiedSkipped: 'S', includeCopiedDetail: 'D' };

async function one(c) {
  switch (c.k) {
    case 'D': return [hx(strip(wt.worktreeDirName(c.name, c.id))), `D ${hx(c.name)} ${hx(c.id)}`];
    case 'W': {
      const rows = wt.parseWorktrees({ out: c.text });
      return [`${rows.length}:` + rows.map(r => `${hx(r.path)},${ox(r.head)},${ox(r.branch)}`).join('|'), `W ${hx(c.text)}`];
    }
    case 'N': {
      wt.setGit({ code: c.ok ? 0 : 1, out: c.out });
      let verdict = 'K';
      try { await wt.checkBranchName('top', c.raw); } catch (e) {
        if (!(e instanceof wt.WireError)) throw e;
        const key = e.wire.key.replace('wireWork.worktree.err.', '');
        verdict = { branchNameEmpty: 'E', branchNameBad: 'B', branchNameDash: 'D', branchNameAt: 'A' }[key] ?? (key === 'branchNameInvalid' ? 'I:' + hx(strip(e.wire.args.name)) : '?');
      }
      return [verdict, `N ${hx(c.raw)} ${c.ok ? 1 : 0} ${hx(c.out)}`];
    }
    case 'B': {
      const used = new Map();
      for (const [b, d] of c.used) used.set(b, d);
      const res = wt.parseBranches({ out: c.out }, used, { branch: c.head ?? undefined });
      const rows = res.branches.map(b => `${hx(b.name)},${b.current ? 1 : 0},${ox(b.usedBy)},${ox(strip(b.time))},${ox(strip(b.subject))}`);
      return [`${rows.length}:` + rows.join('|'), `B ${hx(c.out)} ${ox(c.head)} ${c.used.length}${c.used.map(([b, d]) => ` ${hx(b)},${hx(d)}`).join('')}`];
    }
    case 'C': {
      const record = { sourceRoot: c.name, copy: c.inc === null ? undefined : { included: c.inc, excluded: c.exc } };
      return [KEY[wt.copyNoticeWire(record).key] + ':' + hx(wt.copyNotice(record)), `C ${hx(c.name)} ${num(c.inc)} ${num(c.exc)}`];
    }
    case 'G': return [hx(c.n.toLocaleString('en-US')), `G ${c.n}`];
    case 'S': {
      const note = wt.startStateNote({ written: c.w, deleted: c.d }, c.compare);
      const key = note.i18n.key.endsWith('startCompare') ? 'C' : 'R';
      return [key + ':' + hx(note.text), `S ${c.w} ${c.d} ${c.compare ? 1 : 0}`];
    }
    case 'X': {
      const note = wt.includeNote({ copied: c.copied, existing: c.existing, skipped: c.skipped });
      return [INCLUDE[note.i18n.key.split('.').pop()] + ':' + hx(note.text), `X ${c.copied} ${c.existing} ${c.skipped}`];
    }
    case 'F': return [hx(strip(wt.includeFailed(new Error(c.reason)).text)), `F ${hx(c.reason)}`];
    case 'Q': {
      const note = wt.setupNote({ setupCommand: 'x' }, () => (c.started ? true : { reason: c.reason }));
      return [hx(strip(note.text)), `Q ${c.started ? 1 : 0} ${hx(c.reason)}`];
    }
    case 'A': {
      const record = { baseRef: c.ref, baseOid: c.oid, branch: 'b' };
      const extras = Array.from({ length: c.extras }, (_, i) => ({ key: `e${i}`, args: {} }));
      const w = wt.worktreeNoticeWire(record, c.title ?? undefined, extras);
      const key = NOTICE.indexOf(w.key.split('.').pop());
      return [`${key}:${ox(w.args.title)}:${hx(strip(w.args.base))}`, `A ${ox(c.title)} ${c.extras} ${hx(c.ref)} ${hx(c.oid)}`];
    }
    case 'K': return [hx(strip(wt.worktreeNotice({ baseRef: c.ref, baseOid: c.oid, branch: c.branch }, c.title ?? undefined))), `K ${ox(c.title)} ${hx(c.ref)} ${hx(c.oid)} ${hx(c.branch)}`];
    case 'V': {
      const env = wt.worktreeEnv(c.port === null ? { port: undefined } : { port: c.port });
      return [env.LAIR_PORT === undefined ? '-' : hx(env.LAIR_PORT), `V ${num(c.port)}`];
    }
    case 'T': return [hx(wt.tailLines(Buffer.from(c.text, 'utf8'), c.max)), `T ${hx(c.text)} ${c.max}`];
    case 'P': {
      const a = new wt.Alloc();
      for (const p of c.claims) a.portClaims.add(p);
      c.live.forEach((p, i) => a.records.set('l' + i, { stage: 'live', port: p }));
      c.removed.forEach((p, i) => a.records.set('r' + i, { stage: 'removed', port: p }));
      wt.setFree(c.free.map(x => x === 1));
      const got = await a.allocatePort();
      const csv = v => (v.length ? v.join(',') : '-');
      return [got === undefined ? '-' : String(got), `P ${csv(c.claims)} ${csv(c.live)} ${c.free.length ? c.free.join('') : '-'}`];
    }
    default: throw new Error('bad case ' + c.k);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const out = [];
for (const c of cases) out.push((await one(c)).join('\t'));
process.stdout.write(out.join('\n') + '\n');
if (kd1) process.stderr.write(`KD-1 ${kd1}\n`);
