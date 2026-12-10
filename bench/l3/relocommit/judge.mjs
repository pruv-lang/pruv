// LMAP-TZ / LMAP-ZS output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>\t<row>` line per case.
// run.py's lair copy holds Lair dc75b4738 src/backend/path-compare.ts and project-relocate/map.ts as written (`.ts` added to
// relative imports) plus commit_ts.ts / commit_spec.ts: the exact source lines of project-relocate/commit.ts (the inside filter
// and hold list, the settings-key conflict, the first archive pick, abandonRename, abandon, the archive merge, the repo
// groups, the repair output cut, the session id union, the session folder filter, the rule-target remap, mapWorktree,
// recoverRename, recover) each in a small wrapper with fake deps / fs. The spec file differs from the TS one only by the KDs of
// README.md: KD-1 withinPath / map demand absolute paths, KD-3 repair output trims ASCII whitespace only, KD-4 a path over
// 1 MB counts as outside / stays as it is, KD-5 the 500-unit cut drops a character that would straddle the cut.
// The judge runs as linux with cwd '/'. Texts are `x` + UTF-8 hex, lists comma-joined or `_`.
//   I inside_records  -> <picked idx>|<hold hexes>          W map_worktrees -> items `;`, fields `|` (`-` absent)
//   C settings_conflict -> 0/1                               F first_archives / M merge_archives -> <conflict>:<kept idx>
//   G repair_groups   -> <ran>:<root>=<dirs>,...             O repair_out -> hex          S session_union -> hexes
//   D folders_within  -> idx                                 K rule_targets -> <changed>:<keys>:<source idx>
//   V needs_reverse   -> 0/1                                 Y abandon_rename -> label    Z abandon_plain -> <removed>:<thrown>
//   E recover_steps   -> <reverse><rollback>                 Q recover_notice -> <notice>:<removed>
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';
import { readFileSync } from 'node:fs';

Object.defineProperty(process, 'platform', { value: 'linux', configurable: true });
process.chdir('/');
const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('commit_ts.ts');
const spec = await load('commit_spec.ts');
const cases = JSON.parse(readFileSync(casesPath, 'utf8'));

const hx = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const lst = xs => (xs.length ? xs.join(',') : '_');
const optx = v => (v === null || v === undefined ? '-' : hx(v));
const b = x => (x ? '1' : '0');

// the WorktreeRecord the TS block reads, from the case's flat record
const record = r => ({
  sourceRoot: r.sourceRoot, dir: r.dir, ...(r.prepRoot !== null ? { prepRoot: r.prepRoot } : {}), ...(r.managedDir !== null ? { managedDir: r.managedDir } : {}),
  stage: r.removed ? 'removed' : 'ready', kind: r.kind, sessionIds: r.sessionIds,
  ...(r.manifest !== null ? { copy: { manifestFile: r.manifest, ...(r.backup !== null ? { lastApply: { backupDir: r.backup } } : {}) } } : {}),
  ...(r.log !== null ? { setup: { logFile: r.log } } : {}),
});
const moves = ms => ms.map((m, i) => ({ fromDir: m.from, toDir: 't' + i, exists: m.exists, conflict: m.conflict }));

function runCase(m, c) {
  switch (c.k) {
    case 'I': {
      const recs = c.records.map(record);
      const r = m.insideBlock({ worktreeRecords: () => recs }, { from: c.from, to: c.to });
      return `${lst(r.records.map(x => String(recs.indexOf(x))))}|${lst(r.held.map(hx))}`;
    }
    case 'W': {
      const recs = c.records.map(record);
      const out = m.mapBlock(c.from, c.to, c.picked.map(i => recs[i]));
      return out.map(x => [hx(x.sourceRoot), hx(x.dir), optx(x.prepRoot), optx(x.managedDir), optx(x.copy?.manifestFile), optx(x.copy?.lastApply?.backupDir), optx(x.setup?.logFile)].join('|')).join(';');
    }
    case 'C': return b(m.settingsBlock(c.from, c.to, c.keys));
    case 'F': { const r = m.firstBlock(moves(c.moves)); return `${b(r.conflict)}:${lst(r.keep.map(String))}`; }
    case 'M': { const r = m.mergeBlock(c.jobFrom, moves(c.moves)); return `${b(r.conflict)}:${lst(r.keep.map(String))}`; }
    case 'G': {
      const recs = c.records.map(record);
      const r = m.repairBlock(c.from, c.to, c.picked.map(i => recs[i]), c.unmanaged);
      return `${b(r.repairRan)}:${lst(r.repos.map(x => `${hx(x.sourceRoot)}=${lst(x.worktreeDirs.map(hx))}`))}`;
    }
    case 'O': return hx(m.repairOut(c.out));
    case 'S': {
      const recs = c.records.map(record);
      return lst(m.sessionBlock(c.planIds, c.picked.map(i => recs[i])).map(hx));
    }
    case 'D': return lst(m.folderBlock(c.from, c.folders).map(String));
    case 'K': {
      const r = m.ruleBlock(c.from, c.to, c.keys);
      return r === undefined ? '0:_:_' : `1:${lst(r.keys.map(hx))}:${lst(r.sources.map(String))}`;
    }
    case 'V': return b(m.abandonRun({ mode: 'rename', stage: c.stage, failures: 0, toPresent: c.toPresent, fromPresent: c.fromPresent, reverseFails: false }).renamed);
    case 'Y': {
      const r = m.abandonRun({ mode: 'rename', stage: c.stage, failures: c.failures, toPresent: c.toPresent, fromPresent: c.fromPresent, reverseFails: !c.reversedOk });
      return r.label;
    }
    case 'Z': {
      const r = m.abandonRun({ mode: 'plain', stage: 'archive', failures: c.failures, repairKept: c.repairKept, toPresent: false, fromPresent: false, reverseFails: false });
      return `${b(r.removed)}:${r.label}`;
    }
    case 'E': {
      const r = m.recoverRun({ rename: c.rename, action: c.action, failures: 0, reverseFails: false });
      return `${b(r.renamed)}${b(r.rollbacks > 0)}`;
    }
    case 'Q': {
      const r = m.recoverRun({ rename: c.rename, action: c.action, failures: c.failures, reverseFails: !c.reversedOk });
      return `${r.label}:${b(r.removed)}`;
    }
    default: throw new Error('kind ' + c.k);
  }
}

const out = [];
for (const c of cases) {
  const a = runCase(ts, c);
  const s = runCase(spec, c);
  let row = '';
  if (a !== s) row = c.rel ? 'KD-1' : c.big ? 'KD-4' : c.kd3 ? 'KD-3' : c.kd5 ? 'KD-5' : 'UNEXPLAINED';
  out.push([a, s, row].join('\t'));
}
process.stdout.write(out.join('\n') + '\n');
