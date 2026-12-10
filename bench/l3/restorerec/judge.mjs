// LMAP-EU / LMAP-ZI output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case.
// run.py's lair copy holds restore.ts: the Lair dc75b4738 line ranges of src/backend/restore.ts, backup.ts and store.ts (checked by
// sha16, run.py PIECES) after a header of stubs for the imports they call (node:path is real; realpath / readdir /
// readManifestObject / readFileSync / lastRestoreFile / isWireText read the case's world from globalThis.G;
// recordsBackupFingerprint gives the case's fingerprint). The inside-data block of inspectRecordsBackup is wrapped in
// insideData(root, dataDirectory). Node strips the types and runs the lines as
// written. spec.ts is restore.ts with KD-1..4 edited in (README.md "Intent / bug / accident"). Run with TZ=UTC.
//
//   S  safeEntry(path, archive) -> 1 / 0
//   J  findJobUpgradeBackup('/d', jobId, format) -> the picked entry index or -1
//   U  upgradeBackupName(name) -> `<from>:<to>` or -1;  V  UPDATE_JOB_ID.test(id) -> 1 / 0
//   F  upgradeBackupFolder(dir), printed as hex
//   X  LEFTOVER.exec(name) -> `<Old|Staging>:<14 digits as a number>` or -1
//   R  readLastRestore('/d') -> `null` or `<ok 0/1>:<Restored|RolledBack|Stuck or -1>`
//   T  `<tagOutcome tags 0/1>:<backupOutcomeOf defined 0/1>`
//   N  insideData(root, data) -> `insideData` (it throws) or 0
//   G  requireSameRecordsBackup({ path, fingerprint }, planPath, planFingerprint) -> 1 or `backupChanged`
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const mods = [await load('restore.ts'), await load('spec.ts')];

const OUTCOMES = { restored: 'Restored', 'rolled-back': 'RolledBack', stuck: 'Stuck' };
const key = e => e?.text?.key ? e.text.key.replace(/^wireRecords\.(restore|leftover)\./, '') : e instanceof TypeError ? 'TypeError' : `ERR ${e}`;

async function run(m, c) {
  globalThis.G = c.g ?? {};
  try {
    switch (c.p) {
      case 'S': return m.safeEntry(c.path, c.archive) ? '1' : '0';
      case 'J': {
        const r = await m.findJobUpgradeBackup('/d', c.job, c.format);
        return r === undefined ? '-1' : String(c.g.dirs['/d 갱신 전 백업'].findIndex(e => r === `/d 갱신 전 백업/${e.name}`));
      }
      case 'U': { const r = m.upgradeBackupName(c.name); return r ? `${r.from}:${r.to}` : '-1'; }
      case 'V': return m.UPDATE_JOB_ID.test(c.id) ? '1' : '0';
      case 'F': return Buffer.from(m.upgradeBackupFolder(c.dir), 'utf8').toString('hex');
      case 'X': { const x = m.LEFTOVER.exec(c.name); return x ? `${x[1] === 'old' ? 'Old' : 'Staging'}:${Number(x.slice(2).join(''))}` : '-1'; }
      case 'R': {
        const r = m.readLastRestore('/d');
        return r === null ? 'null' : `${r.ok ? 1 : 0}:${OUTCOMES[r.outcome] ?? '-1'}`;
      }
      case 'N': { await m.insideData(c.root, c.data); return '0'; }
      case 'G': { m.requireSameRecordsBackup({ path: c.path, fingerprint: c.fp }, c.planPath, c.planFp); return '1'; }
      case 'T': {
        const v = c.value === 'UNDEF' ? undefined : structuredClone(c.value);
        const tagged = m.tagOutcome(v, { kind: 'failed', detail: '' });
        const t = v !== null && typeof v === 'object' && v.backupOutcome?.kind === 'failed' && !(c.value && typeof c.value === 'object' && 'backupOutcome' in c.value);
        return `${t ? 1 : 0}:${m.backupOutcomeOf(c.of === 'UNDEF' ? undefined : c.of) === undefined ? 0 : 1}` + (tagged === v ? '' : 'X');
      }
    }
    throw new Error(`bad case ${c.p}`);
  } catch (e) { return key(e); }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const out = [];
for (const c of cases) out.push((await Promise.all(mods.map(m => run(m, c)))).join('\t'));
process.stdout.write(out.join('\n') + '\n');
