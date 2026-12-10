// LMAP-EE / LMAP-ZH output judge. Usage: TZ=UTC node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case.
// run.py's lair copy holds lair.ts (a stub header for what the port does not take, then the exact source lines at
// dc75b4738, asserted piece by piece: delegation-restore.ts 11-33 and 52-235, runs.ts 144-153, delegation-write.ts
// 905-906, contract.ts 241-252, command-run.ts 14-24, provider-accounts.ts 27 and 248-340) and spec.ts (lair.ts with
// README KD-1 / KD-2 / KD-3). Node strips the types and runs the lines as written.
// The stub header stands in for the left-out lines (README "Not ported"): processExists reads the case's live pids,
// readFileSync / readOutputTail the case's files, wire texts are `{ key, args }`, commandResultFile appends `.result`,
// everKeys / everKeysEscaped are filled from the case, tablesOf only builds failureTable (no memo).
// Encodings (harness.rs prints the same); h(t) = `utf8 bytes:fnv32`, a(meta) = `-` or h(string args joined by U+0001):
//   B -> `touched|holds|writes|items`: holds `group:id,id;...` in call order (0 exit, 1 restored, 2 unknown, 3 corrected),
//        writes `id:attemptIds:opId~wasWriting,...;...`, items space-joined
//        `status/appExit/reason/process/notice queued/corrected correctionDelivered/mainApply/errorParts/fileError/runs/ops/attempts`
//        with fileError `-` or `h(text)~a(meta)`
//   E -> `h(outputFileError)~a(outputFileErrorI18n)`; C -> `h(error)/h(reason)/h(reasonEn)` (-1 none);
//   T -> h(result) of restoreCommandEnd (the redacted tail; `-` none); L -> the run index (-1 none); A -> 1 or 0.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('lair.ts');
const spec = await load('spec.ts');

const REASON = { fileMissingGone: 1, fileMissingUnchecked: 2, notReaped: 3, worker: 4, workerGone: 5, workerUnchecked: 6 };
const PROCESS = { gone: 1, unchecked: 2 };
const GROUP = { 'wireWork.held.exitDelegation': 0, 'wireWork.held.restoredDelegation': 1, 'wireWork.held.unknownDelegation': 2,
  'wireWork.held.correctedDelegation': 3 };
function h(s) {
  const b = Buffer.from(s, 'utf8');
  let x = 2166136261;
  for (let i = 0; i < b.length; i++) x = Math.imul(x ^ b[i], 16777619) >>> 0;
  return `${b.length}:${x.toString(16).padStart(8, '0')}`;
}
const meta = i => i === undefined ? '-' : h(Object.values(i.args ?? {}).filter(v => typeof v === 'string').join('\u0001'));
const list = (v, sep = ',') => v.length ? v.join(sep) : '_';

// item.error back to the end_error_parts code: first part 1 exit code / 2 signal / 3 unknown signal, + 4 notReaped
function errorParts(e) {
  if (e === undefined) return 0;
  let p = e.startsWith('종료 코드') ? 1 : e.startsWith('셸이 신호(알 수 없음)') ? 3 : e.startsWith('셸이 신호(') ? 2 : 0;
  if (e.includes('남긴 프로세스를 모두 끝냈는지 확인하지 못했어')) p += 4;
  return p;
}

function item(d) {
  const key = d.unknownReasonI18n?.key?.replace('wireWork.unknown.', '');
  const ofe = d.outputFileError === undefined ? '-' : `${h(d.outputFileError)}~${meta(d.outputFileErrorI18n)}`;
  return [d.status, d.interruption === 'app-exit' ? 1 : 0, key === undefined ? 0 : REASON[key] ?? 9,
    d.unknownProcess === undefined ? 0 : PROCESS[d.unknownProcess] ?? 9,
    `${d.restartNotice === true ? 1 : 0}${d.restartQueued ? 1 : 0}`,
    `${d.correctedAt !== undefined ? 1 : 0}${d.correctionDeliveredTurnId !== undefined ? 1 : 0}`, d.mainApply ? 1 : 0,
    errorParts(d.error), ofe, list((d.runs ?? []).map(r => r.end ?? '-'), '.'),
    list((d.mode === 'write' && d.write ? d.write.ops ?? [] : []).map(o => o.stage), '.'),
    list((d.mode === 'write' && d.write ? d.write.attempts : []).map(a => a.status), '.')].join('/');
}

function one(m, c0) {
  const c = structuredClone(c0);
  m.setKeys(c.keys ?? [], c.escaped ?? []);
  switch (c.p) {
    case 'B': {
      m.setWorld(c.alive, c.files);
      const holds = [];
      const r = m.recoverDelegationsAtBoot(c.session, '2026-12-05T00:00:00.000Z', (ids, text, i18n) => holds.push(`${GROUP[i18n.key] ?? 9}:${ids.join(',')}`));
      const writes = r.writes.map(w => `${w.delegationId}:${w.attemptIds.join(',')}:${w.ops.map(o => `${o.id}~${o.wasWriting ? 1 : 0}`).join(',')}`);
      return `${r.touched ? 1 : 0}|${list(holds, ';')}|${list(writes, ';')}|${(c.session.delegations ?? []).map(item).join(' ')}`;
    }
    case 'E': {
      const d = {};
      const args = c.args === null ? undefined : { ...Object.fromEntries(c.args.map((v, i) => ['a' + i, v])), n: 3 };
      m.recordOutputFileError(d, c.raw, c.i18n ? { key: 'x', ...(args ? { args } : {}) } : undefined);
      return `${h(d.outputFileError)}~${meta(d.outputFileErrorI18n)}`;
    }
    case 'C': {
      const d = {};
      m.recordCommandEndError(d, { failure: c.failure, failed: false, code: null, signal: null, reaped: true, folderHeld: false });
      return d.error === undefined ? '-1' : `${h(d.error)}/${h(d.errorI18n.args.reason)}/${h(d.errorI18n.args.reasonEn)}`;
    }
    case 'T': {
      const raw = { delegationId: 't', attempt: 1, code: 0, reaped: true };
      if (c.tail !== null) raw.tail = c.tail;
      if (c.tailCut !== null) raw.tailCut = c.tailCut;
      m.setWorld([], { '/o/t.result': JSON.stringify(raw), '/o/t': c.fileTail });
      const d = { id: 't', status: 'running', outputFile: '/o/t' };
      m.restoreCommandEnd(d, '2026-12-05T00:00:00.000Z');
      return d.result === undefined ? '-' : h(d.result);
    }
    case 'L': {
      const runs = c.runs === null ? undefined : c.runs;
      const got = m.lastAttemptRun(runs, c.id);
      return String(got === undefined ? -1 : runs.indexOf(got));
    }
    case 'A': return m.attemptLive({ status: c.status }) ? '1' : '0';
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const out = [];
for (const c of cases) out.push(`${one(ts, c)}\t${one(spec, c)}\n`);
process.stdout.write(out.join(''));
