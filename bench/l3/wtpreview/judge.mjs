// LMAP-UE output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>\t<row>` line per case.
// wt_ts.ts / wt_spec.ts are built by run.py from the exact functions of Lair 5144fa1c7 src/backend/worktrees.ts (found by name,
// copied unchanged) under a fake git (`W.run`) and stubbed fs; the spec variant has ASCII white space (README KD-1).
// Rows (texts `x` + UTF-8 hex, lists comma-joined or `_`):
//   T git_reason -> x..     S status_entries -> code:path;...   U unresolved -> 0/1      Z split_z -> list      Y status_summary -> list
//   L planned_paths -> list O overwrite_risks -> list           A ahead_behind -> ok:ahead:behind
//   R remote_lost -> found:count:at     D auto_deletable -> 0/1
//   N clean_counts -> unmerged|tracked|untracked|ignored|nested|count|key:path;...
//   M merge preview -> gate|problems|message   (problems: key[:files:more];...)
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';
import { readFileSync } from 'node:fs';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('wt_ts.ts');
const spec = await load('wt_spec.ts');
const cases = JSON.parse(readFileSync(casesPath, 'utf8'));

const hx = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const lst = xs => (xs.length ? xs.map(hx).join(',') : '_');
const b = x => (x ? '1' : '0');
const key = k => k.replace(/^wireWork\.worktree\./, '');

async function runCase(c, m) {
  m.setWorld(c.w ?? {});
  switch (c.k) {
    case 'T': return hx(m.gitReason({ err: c.err, out: c.out, timedOut: c.timed }));
    case 'S': return (await m.statusEntries('d', c.extra ?? [])).map(e => `${hx(e.code)}:${hx(e.path)}`).join(';') || '_';
    case 'U': return b(await m.unresolved('d'));
    case 'Z': return lst(await m.conflictFiles('d'));
    case 'Y': return lst(await m.statusSummary('d'));
    case 'L': return lst(await m.plannedPaths(m.record, c.inc));
    case 'O': return lst(await m.overwriteRisks('s', c.paths));
    case 'A': {
      try { const r = await m.aheadBehind(m.record); return `1:${r.ahead}:${r.behind}`; } catch { return '0:0:0'; }
    }
    case 'R': {
      const r = await m.remoteLost('d', c.head, m.record.remoteMerges);
      return r ? `1:${r.count}:${r.merge.number}` : '0:0:0';
    }
    case 'D': return b(await m.autoDeletable('s', m.record, c.oid));
    case 'N': {
      const r = await m.cleanPreview(m.record);
      const names = (r.lose.namesI18n ?? []).map(n => `${key(n.key)}:${hx(n.args?.path ?? String(n.args?.count ?? ''))}`).join(';') || '_';
      return `${r.unmerged}|${r.tracked}|${r.untracked}|${r.ignored}|${r.submodules}|${r.lose.count}|${names}`;
    }
    case 'M': {
      const r = await m.mergePreview(m.record);
      if (r.error) return `${key(r.errorI18n.key)}||`;
      const probs = r.problemsI18n.map(p => `${key(p.key)}${p.args?.files !== undefined ? ':' + hx(p.args.files) + ':' + (p.args.more ?? 0) : ''}`).join(';') || '_';
      return `ok|${probs}|${hx(r.message)}`;
    }
    default: throw new Error('kind ' + c.k);
  }
}

const out = [];
for (const c of cases) {
  const a = await runCase(c, ts);
  const s = await runCase(c, spec);
  out.push([a, s, a !== s ? (c.kd || 'UNEXPLAINED') : ''].join('\t'));
}
process.stdout.write(out.join('\n') + '\n');
