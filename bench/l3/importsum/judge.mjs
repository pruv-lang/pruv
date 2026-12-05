import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [lair, casesPath] = process.argv.slice(2);
const pieces = [
  ['src/logic/import-summary.ts', "// 터미널에서 가져온 앞 기록의 요약 넘기기 판정(docs/notes/tool-migration-2026-11-03.md 'M4 설계' 요약 넘기기). 화면과 백엔드가 함께 쓴다.\n" +
    "import type { Compaction, EngineId, Session } from '../shared/contracts';\n" +
    "import type { ImportSummaryStateValue } from '../shared/requests/migrate';\n" +
    "import { threadSlot } from './records';\n" +
    "\n" +
    "type ImportedSession = Pick<Session, 'externalThread' | 'turns' | 'engineThreads'>;\n" +
    "\n" +
    "export type ImportSummaryState = ImportSummaryStateValue;\n" +
    "\n" +
    "/** 가져온 기록이 이 대상(엔진·계정) 밖이라 인계에서 빠지는가. 모델 고르기 안내(renderer/model-picker.ts)와 같은 뜻이다. */\n" +
    "export function importedLeftFor(session: Pick<Session, 'externalThread' | 'turns'>, to: EngineId, account?: string): boolean {\n" +
    "  const external = session.externalThread;\n" +
    "  if (!external) return false;\n" +
    "  if (!session.turns.some(turn => turn.imported)) return false;\n" +
    "  return external.engine !== to || external.source.slice(external.source.indexOf(':') + 1) !== (account ?? 'home');\n" +
    "}\n" +
    "\n" +
    "/** 마지막으로 만든 가져온 기록 요약(버리지 않은 것). 없으면 없다. */\n" +
    "export function importSummaryRecord(compactions: Compaction[] | undefined): Compaction | undefined {\n" +
    "  return [...(compactions ?? [])].reverse().find(item => item.importedSummary !== undefined && !item.importedSummary.discardedAt);\n" +
    "}\n" +
    "\n" +
    "/** 이 대상에 넘길 요약의 상태. 결속이 이미 있거나 가져온 기록이 밖으로 안 나가는 대화가 아니면 off. */\n" +
    "export function importSummaryStateFor(session: ImportedSession & Pick<Session, 'compactions'>, to: EngineId, account?: string): { state: ImportSummaryState; record?: Compaction } {\n" +
    "  if (!importedLeftFor(session, to, account)) return { state: 'off' };\n" +
    "  if (session.engineThreads?.[threadSlot(to, account)]) return { state: 'off' };\n" +
    "  const record = importSummaryRecord(session.compactions);\n" +
    "  if (!record) return { state: 'none' };\n" +
    "  if (record.status === 'running') return { state: 'running', record };\n" +
    "  if (record.status !== 'completed') return { state: 'none', record };\n" +
    "  const confirmed = record.importedSummary?.confirmed.some(item => item.engine === to && item.account === account) === true;\n" +
    "  return { state: confirmed ? 'confirmed' : 'ready', record };\n" +
    "}\n" +
    "\n" +
    "/** 이 대상에 확정된 완료 요약 중 마지막(요약 글이 있고 버리지 않은 것). */\n" +
    "export function confirmedImportSummary(compactions: Compaction[] | undefined, engine: EngineId, account?: string): Compaction | undefined {\n" +
    "  return [...(compactions ?? [])].reverse().find(item => item.importedSummary !== undefined\n" +
    "    && !item.importedSummary.discardedAt\n" +
    "    && item.status === 'completed'\n" +
    "    && Boolean(item.summary?.trim())\n" +
    "    && item.importedSummary.confirmed.some(entry => entry.engine === engine && entry.account === account));\n" +
    "}"],
  ['src/logic/records.ts', "export function threadSlot(engine: EngineId, account?: string): string {\n  return account ? `${engine}:${account}` : engine;\n}"],
  ['src/shared/contracts.ts', "export const ENGINE_IDS: readonly EngineId[] = ['codex', 'claude', 'agy', 'grok', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor'];"],
];

for (const [path, expected] of pieces) {
  const lines = readFileSync(join(lair, path), 'utf8').split('\n');
  const count = expected.split('\n').length;
  const hits = lines.filter((_, i) => lines.slice(i, i + count).join('\n') === expected);
  assert.equal(hits.length, 1, path);
}
const [summary, threadSlot, engines] = pieces.map(([, source]) => source);
const oracle = [threadSlot, engines, summary.replace(/^import .*;$/gm, '')].join('\n');
const { ENGINE_IDS, importedLeftFor, importSummaryRecord, importSummaryStateFor, confirmedImportSummary } =
  await import('data:text/javascript;base64,' + Buffer.from(stripTypeScriptTypes(oracle)).toString('base64'));

const states = ['off', 'none', 'running', 'ready', 'confirmed'];
const statuses = ['running', 'completed', 'other'];
const hex = s => Buffer.from(s ?? '', 'utf8').toString('hex') || '-';
const csv = values => values.join(',') || '~';

for (const c of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  const account = c.account ?? undefined;
  const to = ENGINE_IDS[c.to];
  const slots = Object.fromEntries(c.slots);
  const compactions = c.records.map(([has, discarded, status, summary, confirmed]) => ({
    summary: summary ?? undefined,
    status: statuses[status],
    importedSummary: has ? {
      discardedAt: discarded ? 'now' : undefined,
      confirmed: confirmed.map(([engine, account]) => ({ engine: ENGINE_IDS[engine], account: account ?? undefined })),
    } : undefined,
  }));
  const session = {
    externalThread: c.external ? { engine: ENGINE_IDS[c.from], source: c.source } : undefined,
    turns: c.turns.map(imported => ({ imported })),
    engineThreads: slots,
    compactions: c.missing ? undefined : compactions,
  };
  const index = record => compactions.indexOf(record);
  const target = [c.to, Number(account !== undefined), hex(account)];
  const imported = [Number(Boolean(session.externalThread)), Number(c.turns.some(Boolean)), c.from, hex(c.source), ...target];
  const summaries = [
    csv(compactions.map(r => Number(r.importedSummary !== undefined))),
    csv(compactions.map(r => Number(Boolean(r.importedSummary?.discardedAt)))),
  ];
  const status = csv(c.records.map(r => r[2]));
  const flat = [];
  const ends = c.records.map(r => {
    if (r[0]) flat.push(...r[4]);
    return flat.length;
  });
  const confirmations = [
    csv(flat.map(([engine]) => engine)),
    csv(flat.map(([, account]) => Number(account !== null))),
    csv(flat.map(([, account]) => hex(account))),
    csv(ends),
  ];
  let want, fields;
  switch (c.p) {
    case 'I':
      want = Number(importedLeftFor(session, to, account));
      fields = imported;
      break;
    case 'R':
      want = index(importSummaryRecord(session.compactions));
      fields = summaries;
      break;
    case 'S': {
      const { state, record } = importSummaryStateFor(session, to, account);
      want = [states.indexOf(state), index(record)].join(',');
      const truthySlots = Object.entries(slots).filter(([, value]) => value).map(([key]) => hex(key));
      fields = [...imported, csv(truthySlots),
        ...summaries, status, ...confirmations];
      break;
    }
    case 'C':
      want = index(confirmedImportSummary(session.compactions, to, account));
      fields = [...target, ...summaries, status,
        csv(compactions.map(r => Number(Boolean(r.summary?.trim())))), ...confirmations];
      break;
    default:
      throw new Error('unknown entry ' + c.p);
  }
  console.log(want + '\t' + [c.p, ...fields].join(' '));
}
