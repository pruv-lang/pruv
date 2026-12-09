import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const sources = {
  "src/backend/session-export.ts": "2ae9505329ade757874b213572f2aafca049567a72b91b52a56a92741474f332",
  "src/backend/export-text.ts": "ae1258e6fb9dc2b68f161a14af1aa5a87cc7843649c8273e6352e3cbdf0bf44e",
  "src/backend/engine-names.ts": "9b05b530ed9ea90cdebdae1ad0e8005d40e2fd6af46dcfd164b608d1213c34ce",
  "src/shared/i18n/core.ts": "10d0125d7a524e699201402cdbf9dac6cf88924d3a93ce4b1c57fa4d5237cda3",
  "src/shared/i18n/common.ts": "611a3ef220eccdb64218fe1821313c64a7359775ba5857b6e512ee3db083a73b",
  "src/shared/i18n/result.ts": "b395c883b816412df067e9792e15d38dba3318f57562088bea42308b958f38bd",
  "src/shared/i18n/web.ts": "602618f8c39c35155cc6d3bcb9e14ef906b479e6ca78413236048c6e78e6a1ab",
  "src/shared/i18n/async-question.ts": "5dbd0adadba0eb5a36aa8d76d61446fdbe1c63851dff2488ae2d3ca72200a29c",
  "src/shared/async-reply.ts": "1ca554e73becf7117cae71a750a8d42d1f9ac6e8bdf33b8d53718d4c1dc6c2b4",
  "src/logic/reply-blocks.ts": "d28ac19ade26d5a4f2cb2454c150d2ef265fa305f040c8d1824a25524ae5dc77",
  "src/shared/reply-blocks.ts": "f5c4a973e301a50d12503c1570f0fbfb150c1b49bc54c35e96a7b9d94cd40b01",
  "src/shared/common-memory.ts": "873d49f9070b7b0327fc10b359d2cfe6940eb00491e3c5c06378ac5c10f0bffc",
  "src/shared/contracts.ts": "4c9c9c3cd892c12c7b77620f2b66a10db9092d950a67a04c46fc05b06f1f7a24",
  "src/shared/engine-text.ts": "f65b6753f350b16009f4f13b6f6ea7528dcc5616b2f00f0b38b5580eb53e9e0b",
  "src/logic/engines.ts": "eec7df27aab12ab5474e7b9bb59a9c90edd4c17202990ac1fac29273139af0d0"
};

// Lair dc75b4738, src/backend/session-export.ts. Preserve source line numbers.
const pinned = [
  "// 대화 내보내기(docs/notes/export-restore-2026-09-24.md \"정한 것 — 대화 내보내기\"). 한 대화의 모든 요청을 읽을 수 있는 Markdown 한 파일로 만든다.",
  "// 파일 내용·진행 기록·위임 결과 전문·인계 글·압축 요약은 담지 않고 머리에 그렇게 적는다(4번).",
  "import { splitReply, visibleReply } from '../logic/reply-blocks';",
  "import { asyncReplyDisplay } from '../shared/async-reply';",
  "import { ENGINE_LABELS, type Approval, type Delegation, type DelegationStatus, type EngineId, type Session, type Turn } from '../shared/contracts';",
  "import { uiLocale, type UiLanguage } from '../shared/i18n/core';",
  "import { originLabel } from './engine-names';",
  "import { exportText, type ExportTextKey } from './export-text';",
  "import { t as commonText } from '../shared/i18n/common';",
  "import { t as resultText } from '../shared/i18n/result';",
  "import { t as webText } from '../shared/i18n/web';",
  "",
  "const TURN_STATUS: Record<Turn['status'], ExportTextKey> = {",
  "  running: 'exportDoc.turn.running', 'waiting-approval': 'exportDoc.turn.waitingApproval', stopping: 'exportDoc.turn.stopping', completed: 'exportDoc.turn.completed',",
  "  failed: 'exportDoc.turn.failed', interrupted: 'exportDoc.turn.interrupted', unknown: 'exportDoc.turn.unknown',",
  "};",
  "const APPROVAL_STATUS: Record<Approval['status'], ExportTextKey> = {",
  "  pending: 'exportDoc.approval.pending', accepted: 'exportDoc.approval.accepted', declined: 'exportDoc.approval.declined', expired: 'exportDoc.approval.expired',",
  "};",
  "const DELEGATION_STATUS: Record<DelegationStatus, ExportTextKey> = {",
  "  running: 'exportDoc.delegationStatus.running', completed: 'exportDoc.delegationStatus.completed', failed: 'exportDoc.delegationStatus.failed',",
  "  timeout: 'exportDoc.delegationStatus.timeout', stopped: 'exportDoc.delegationStatus.stopped', interrupted: 'exportDoc.delegationStatus.interrupted',",
  "  unknown: 'exportDoc.delegationStatus.unknown',",
  "};",
  "const CHANGE_KIND: Record<string, ExportTextKey> = {",
  "  added: 'exportDoc.change.added', deleted: 'exportDoc.change.deleted', renamed: 'exportDoc.change.renamed', modified: 'exportDoc.change.modified',",
  "};",
  "",
  "/** 이 컴퓨터 시각으로 \"2026-09-24 10:30\". */",
  "function time(value: string | undefined): string {",
  "  if (!value) return '';",
  "  const date = new Date(value);",
  "  if (Number.isNaN(date.getTime())) return '';",
  "  const pad = (number: number) => String(number).padStart(2, '0');",
  "  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${pad(date.getHours())}:${pad(date.getMinutes())}`;",
  "}",
  "",
  "function firstLine(text: string | undefined, maximum = 200): string {",
  "  const line = (text ?? '').split('\\n').find(item => item.trim())?.trim() ?? '';",
  "  return line.length > maximum ? `${line.slice(0, maximum)}…` : line;",
  "}",
  "",
  "/** 요청·답 글을 그대로 싣되, 닫히지 않은 코드 울타리가 다음 절을 삼키지 않게 닫는다. */",
  "function block(text: string): string {",
  "  const body = text.replace(/\\s+$/, '');",
  "  const fences = body.split('\\n').filter(line => /^\\s*(```|~~~)/.test(line)).length;",
  "  return fences % 2 ? `${body}\\n\\`\\`\\`` : body;",
  "}",
  "",
  "function code(text: string): string {",
  "  const value = text.replace(/\\n/g, ' ');",
  "  return value.includes('`') ? `\\`\\` ${value} \\`\\`` : `\\`${value}\\``;",
  "}",
  "",
  "function engineName(engine: EngineId | undefined, language: UiLanguage): string {",
  "  return engine ? originLabel(engine, language) : '';",
  "}",
  "",
  "function approvalLines(approval: Approval, language: UiLanguage): string[] {",
  "  const status = exportText.in(language, APPROVAL_STATUS[approval.status]);",
  "  if (approval.kind === 'question') {",
  "    return (approval.questions ?? []).map(question => {",
  "      const answer = approval.answers?.[question.question];",
  "      const result = answer ?? exportText.in(language, approval.status === 'declined' ? 'exportDoc.answer.declined' : approval.status === 'pending' ? 'exportDoc.answer.pending' : 'exportDoc.answer.ended');",
  "      return exportText.in(language, 'exportDoc.question', { question: firstLine(question.question, 300), answer: firstLine(result, 500) });",
  "    });",
  "  }",
  "  const what = exportText.in(language, approval.kind === 'command' ? 'exportDoc.approvalKind.command' : 'exportDoc.approvalKind.change');",
  "  return [`- ${what} ${status}${approval.command ? `: ${code(firstLine(approval.command, 300))}` : ''}`];",
  "}",
  "",
  "/** 위임 지시문 전문을 돌려주는 함수(보관한 지시문을 읽는다). 없으면 기록의 task(미리보기일 수 있다)를 쓴다. */",
  "export type DelegationTaskOf = (item: Delegation) => string | undefined;",
  "",
  "function turnSection(session: Session, turn: Turn, index: number, language: UiLanguage, taskOf?: DelegationTaskOf): string[] {",
  "  const lines: string[] = [];",
  "  const locale = uiLocale(language);",
  "  const engine = engineName(turn.execution?.engine ?? session.engine, language);",
  "  const model = turn.execution?.model;",
  "  lines.push(`${exportText.in(language, 'exportDoc.request', { n: index + 1, time: time(turn.createdAt) })}${engine ? ` · ${engine}${model ? ` ${model}` : ''}` : ''}`, '');",
  "  if (turn.handoff) lines.push(exportText.in(language, 'exportDoc.handoff', { engines: turn.handoff.from.map(id => originLabel(id, language)).join('·'), chars: turn.handoff.chars.toLocaleString(locale) }), '');",
  "  if (turn.delivery) lines.push(exportText.in(language, 'exportDoc.delivery', { count: turn.delivery.delegationIds.length }), '');",
  "  if (turn.prompt.trim()) lines.push(block(asyncReplyDisplay(turn.prompt, language)), '');",
  "  if (turn.attachments?.length) {",
  "    lines.push(exportText.in(language, 'exportDoc.attachments'));",
  "    for (const file of turn.attachments) lines.push(`- ${file.name} (${code(file.path)}${file.mode === 'copy' ? exportText.in(language, 'exportDoc.attachmentCopy') : ''})`);",
  "    lines.push('');",
  "  }",
  "  if (turn.steers?.length) {",
  "    lines.push(exportText.in(language, 'exportDoc.steers'));",
  "    for (const steer of turn.steers) lines.push(`- ${time(steer.createdAt)} · ${firstLine(asyncReplyDisplay(steer.text, language), 2000)}`);",
  "    lines.push('');",
  "  }",
  "  const decisions = (turn.approvals ?? []).flatMap(approval => approvalLines(approval, language));",
  "  if (decisions.length) lines.push(exportText.in(language, 'exportDoc.approvals'), ...decisions, '');",
  "  const status = exportText.in(language, TURN_STATUS[turn.status]);",
  "  lines.push(`${exportText.in(language, 'exportDoc.reply', { status })}${turn.completedAt ? ` · ${time(turn.completedAt)}` : ''}`, '');",
  "  // 아직 받는 중인 답은 화면과 같이 구분자 블록을 가려 내보낸다(공통 기억 후보가 파일로 새지 않게, docs/notes/common-memory-2026-10-03.md 논쟁 10).",
  "  const streaming = turn.status === 'running' || turn.status === 'waiting-approval' || turn.status === 'stopping';",
  "  const reply = streaming ? visibleReply(turn.reply, true) : splitReply(turn.reply).body;",
  "  if (reply.trim()) lines.push(block(reply), '');",
  "  if (turn.error) lines.push(`> ${exportText.in(language, turn.status === 'interrupted' ? 'exportDoc.reason.interrupted' : turn.status === 'unknown' ? 'exportDoc.reason.unknown' : 'exportDoc.reason.failed')}: ${firstLine(turn.error, 1000)}`, '');",
  "  const report = turn.report;",
  "  if (report && (report.verified?.length || report.unverified?.length || report.remaining?.length)) {",
  "    lines.push(exportText.in(language, 'exportDoc.report'));",
  "    for (const [label, items] of [['web.share.reportVerified', report.verified], ['web.share.reportUnverified', report.unverified], ['web.share.reportRemaining', report.remaining]] as const) {",
  "      for (const item of items ?? []) lines.push(`- ${webText.in(language, label)}: ${firstLine(item, 1000)}`);",
  "    }",
  "    lines.push('');",
  "  }",
  "  const changed = new Set((turn.changes ?? []).map(change => change.path));",
  "  if (turn.changes?.length) {",
  "    lines.push(exportText.in(language, 'exportDoc.changes'));",
  "    for (const change of turn.changes) {",
  "      const kind = CHANGE_KIND[change.kind];",
  "      lines.push(`- ${code(change.path)} · ${kind ? exportText.in(language, kind) : change.kind} (+${change.added} −${change.removed})`);",
  "    }",
  "    if (turn.changesDropped) lines.push(exportText.in(language, 'exportDoc.changesMore', { count: turn.changesDropped }));",
  "    lines.push('');",
  "  }",
  "  const mentioned = (turn.resultFiles ?? []).filter(file => !changed.has(file.path));",
  "  if (mentioned.length) {",
  "    lines.push(exportText.in(language, 'exportDoc.results'));",
  "    for (const file of mentioned) lines.push(`- ${code(file.path)}${file.source === 'changed' ? exportText.in(language, 'exportDoc.resultChanged') : ''}`);",
  "    lines.push('');",
  "  }",
  "  const delegations = (session.delegations ?? []).filter(item => item.turnId === turn.id);",
  "  if (delegations.length) {",
  "    lines.push(exportText.in(language, 'exportDoc.delegations'));",
  "    for (const item of delegations) {",
  "      const mode = resultText.in(language, `result.deleg.mode.${item.mode}`);",
  "      lines.push(`- ${engineName(item.engine, language)} ${item.model} · ${mode} · ${exportText.in(language, DELEGATION_STATUS[item.status])}: ${firstLine(taskOf?.(item) ?? item.task, 300)}`);",
  "    }",
  "    lines.push('');",
  "  }",
  "  if (turn.usage) lines.push(exportText.in(language, 'exportDoc.usage', { input: turn.usage.inputTokens.toLocaleString(locale), output: turn.usage.outputTokens.toLocaleString(locale) }), '');",
  "  for (const item of (session.compactions ?? []).filter(compaction => compaction.afterTurnId === turn.id)) {",
  "    const statusKey = TURN_STATUS[item.status as Turn['status']];",
  "    lines.push(exportText.in(language, 'exportDoc.compaction', {",
  "      time: time(item.createdAt),",
  "      trigger: exportText.in(language, item.trigger === 'auto' ? 'exportDoc.trigger.auto' : 'exportDoc.trigger.manual'),",
  "      status: statusKey ? exportText.in(language, statusKey) : item.status,",
  "    }), '');",
  "  }",
  "  return lines;",
  "}",
  "",
  "/** 대화 하나의 Markdown. now는 내보낸 시각이고, memories 는 그 대화의 대화 범위 기억 글(있을 때만 끝에 절을 붙인다). language 는 문서 고정 글의 언어다. */",
  "export function sessionMarkdown(session: Session, now: Date, memories: string[], language: UiLanguage, taskOf?: DelegationTaskOf): string {",
  "  const pending = (session.queue ?? []).length;",
  "  const lines = [",
  "    `# ${firstLine(session.title, 300) || exportText.in(language, 'exportDoc.untitled')}`, '',",
  "    // 폴더 없는 대화는 앱 내부 중립 폴더 경로 대신 '작업 폴더 없음'을 쓴다(B-1029 13번).",
  "    session.noFolder ? `- ${commonText.in(language, 'common.noWorkFolder')}` : exportText.in(language, 'exportDoc.head.folder', { path: code(session.projectPath) }),",
  "    exportText.in(language, 'exportDoc.head.times', { created: time(session.createdAt), updated: time(session.updatedAt), count: session.turns.length.toLocaleString(uiLocale(language)) }),",
  "    exportText.in(language, 'exportDoc.head.exported', { time: time(now.toISOString()) }),",
  "    exportText.in(language, 'exportDoc.head.included'),",
  "    exportText.in(language, 'exportDoc.head.excluded', { pending: pending ? exportText.in(language, 'exportDoc.head.pending', { count: pending }) : '' }),",
  "    '',",
  "  ];",
  "  session.turns.forEach((turn, index) => lines.push('---', '', ...turnSection(session, turn, index, language, taskOf)));",
  "  if (memories.length) lines.push('---', '', exportText.in(language, 'exportDoc.memories'), '', ...memories.map(text => `- ${firstLine(text, 1000)}`), '');",
  "  return `${lines.join('\\n').replace(/\\n{3,}/g, '\\n\\n').trimEnd()}\\n`;",
  "}",
  "",
  "/** 저장 창의 기본 파일 이름: \"제목(40자까지)-날짜.md\". 파일 이름에 못 쓰는 글자는 바꾼다(6번). */",
  "export function sessionExportName(session: Session, now: Date, language: UiLanguage): string {",
  "  const title = (session.title.split('\\n').find(line => line.trim()) ?? '').trim().slice(0, 40).replace(/[\\\\/:*?\"<>|\\u0000-\\u001f\\u007f]/g, '_').replace(/^\\.+/, '').trim() || exportText.in(language, 'exportDoc.fileFallback');",
  "  return `${title}-${time(now.toISOString()).slice(0, 10)}.md`;",
  "}"
];

const [, , lair, fixturesPath, wirePath, expectedPath] = process.argv;
const source = {};
for (const [file, sha] of Object.entries(sources)) {
  const bytes = readFileSync(join(lair, file));
  assert.equal(createHash('sha256').update(bytes).digest('hex'), sha, file);
  source[file] = bytes.toString('utf8');
}
const exportPath = 'src/backend/session-export.ts';
const exportLines = source[exportPath].trimEnd().split('\n');
assert.equal(exportLines.length, pinned.length);
pinned.forEach((line, index) => assert.equal(exportLines[index], line, exportPath + ':' + (index + 1)));
const lines = (file, start, end) => source[file].split('\n').slice(start - 1, end).join('\n');

function load(code, imports, names) {
  const body = stripTypeScriptTypes(code.replace(/^import .*$/gm, '').replace(/^export /gm, ''));
  return new Function(...Object.keys(imports), body + '\nreturn {' + names.join(',') + '};')(...Object.values(imports));
}

const core = load(source['src/shared/i18n/core.ts'], {},
  ['defineKo', 'defineEn', 'makeText', 'withBatchim', 'withJosa', 'uiLanguage', 'uiLocale']);
const dict = name => load(source['src/shared/i18n/' + name + '.ts'], core, ['t']).t;
const { exportText } = load(source['src/backend/export-text.ts'], core, ['exportText']);
const commonText = dict('common');
const resultText = dict('result');
const webText = dict('web');
const { asyncReplyDisplay } = load(source['src/shared/async-reply.ts'],
  { ...core, asyncText: dict('async-question') }, ['asyncReplyDisplay']);
const contracts = load(lines('src/shared/contracts.ts', 466, 476), {},
  ['ENGINE_IDS', 'ENGINE_LABELS', 'RETIRED_ENGINE_IDS', 'RETIRED_ENGINE_LABELS', 'LAIR_ORIGIN']);
const { isRetiredEngine } = load(lines('src/logic/engines.ts', 4, 6), contracts, ['isRetiredEngine']);
const { names } = load('const names = {\n' + lines('src/shared/engine-text.ts', 1368, 1369) + '\n};',
  { MODE_NAMES_KO: {}, MODE_NAMES_EN: {} }, ['names']);
const { originLabel } = load(lines('src/backend/engine-names.ts', 37, 40), {
  ...contracts, isRetiredEngine, ENGINE_TEXT: { names }, engineText: (table, language) => table[language],
}, ['originLabel']);

function edit(text, before, after, count) {
  const matches = typeof before === 'string' ? text.split(before).length - 1 : [...text.matchAll(before)].length;
  assert.equal(matches, count, String(before));
  return text.replaceAll(before, () => after);
}

const A = '[\t\n\v\f\r ]'.replaceAll('\t', '\\t').replaceAll('\n', '\\n')
  .replaceAll('\v', '\\v').replaceAll('\f', '\\f').replaceAll('\r', '\\r');
const trim = ".replace(/^" + A + "+|" + A + "+$/g, '')";
const trimEnd = ".replace(/" + A + "+$/, '')";
const safeCut = (text, maximum) => 'cut(' + text + ', ' + maximum + ')';
function cut(text, maximum) {
  let end = maximum < 0 ? Math.max(0, text.length + maximum) : Math.min(maximum, text.length);
  if (end > 0 && end < text.length &&
      /[\uD800-\uDBFF]/.test(text[end - 1]) && /[\uDC00-\uDFFF]/.test(text[end])) end--;
  return text.slice(0, end);
}

const replySource = source['src/logic/reply-blocks.ts'];
const replyFixed = load(source['src/shared/reply-blocks.ts'], {}, ['MEMORY_DELIM', 'NEXT_DELIM', 'REPORT_DELIM', 'REPORT_HEADINGS']);
const candidate = lines('src/shared/common-memory.ts', 72, 77);
function replies(spec) {
  let code = candidate + '\n' + replySource;
  if (spec) {
    // These are the same edits as the copied replyblocks port.
    code = edit(code, '[^\\\\w\\\\s<`]', '[^\\\\w\\\\t\\\\n\\\\v\\\\f\\\\r <`]', 1);
    code = edit(code, '\\\\s', A.replaceAll('\\', '\\\\'), 9);
    code = edit(code, /(?<!\\)\\s/g, A, 21);
    code = edit(code, '.trim()', trim, 9);
    code = edit(code, '.trimEnd()', trimEnd, 3);
    code = edit(code, 'content.slice(0, 200)', safeCut('content', '200'), 1);
  }
  return load(code, { ...replyFixed, cut }, ['visibleReply', 'splitReply']);
}

function exporter(spec) {
  let code = source[exportPath] + '\n' +
    'function head(session, now, language) {\n' + exportLines.slice(149, 160).join('\n') + '\nreturn lines; }\n' +
    'function memorySection(memories, language) { const lines = [];\n' + exportLines[161] + '\nreturn lines; }\n' +
    'function finish(text) {\n' + exportLines[162].replace("lines.join('\\n')", 'text') + '\n}';
  if (spec) {
    code = edit(code, '.trim()', trim, 7);
    code = edit(code, '.trimEnd()', trimEnd, 2);
    code = edit(code, '\\s', A, 2);
    code = edit(code, 'line.slice(0, maximum)', safeCut('line', 'maximum'), 1);
    const title = "(session.title.split('\\n').find(line => line" + trim + ") ?? '')" + trim;
    code = edit(code, title + '.slice(0, 40)', safeCut(title, 40), 1);
  }
  return load(code, { ...core, ...replies(spec), exportText, commonText, resultText, webText,
    asyncReplyDisplay, originLabel, cut },
  ['firstLine', 'block', 'code', 'time', 'turnSection', 'sessionMarkdown', 'sessionExportName',
    'head', 'memorySection', 'finish', 'TURN_STATUS', 'APPROVAL_STATUS', 'DELEGATION_STATUS', 'CHANGE_KIND']);
}

const ts = exporter(false);
const spec = exporter(true);
const now = new Date('2026-12-05T17:20:00Z');
const serialized = rows => rows.map(row => row + '\n').join('');
const taskOf = item => item.fullTask;
const turnStatuses = Object.keys(ts.TURN_STATUS);
const approvalStatuses = Object.keys(ts.APPROVAL_STATUS);
const delegationStatuses = Object.keys(ts.DELEGATION_STATUS);
const docLabel = (language, key, params) => exportText.in(language, 'exportDoc.' + key, params);

function parts(language, key, names, params = {}) {
  const sentinels = names.map((_, index) => '\0' + index + '\0');
  const formatted = docLabel(language, key, {
    ...params, ...Object.fromEntries(names.map((name, index) => [name, sentinels[index]])),
  });
  const output = [];
  let rest = formatted;
  for (const marker of sentinels) {
    const at = rest.indexOf(marker);
    assert.ok(at >= 0, key);
    output.push(rest.slice(0, at));
    rest = rest.slice(at + marker.length);
  }
  return [...output, rest];
}

function labels(language) {
  const group = keys => keys.map(key => docLabel(language, key));
  return [
    ...parts(language, 'question', ['question', 'answer']),
    ...group(['answer.declined', 'answer.pending', 'answer.ended', 'approvalKind.command', 'approvalKind.change']),
    ...group(Object.values(ts.APPROVAL_STATUS).map(key => key.slice(10))),
    ...parts(language, 'reply', ['status']),
    ...group(Object.values(ts.TURN_STATUS).map(key => key.slice(10))),
    ...group(['reason.interrupted', 'reason.unknown', 'reason.failed',
      'attachments', 'attachmentCopy', 'steers', 'approvals', 'report', 'changes', 'results',
      'resultChanged', 'delegations', 'memories']),
    ...['Verified', 'Unverified', 'Remaining'].map(key => webText.in(language, 'web.share.report' + key)),
    ...group(Object.values(ts.CHANGE_KIND).map(key => key.slice(10))),
    ...group(Object.values(ts.DELEGATION_STATUS).map(key => key.slice(10))),
    ...parts(language, 'compaction', ['time', 'trigger', 'status']),
    ...group(['trigger.auto', 'trigger.manual', 'untitled']),
    commonText.in(language, 'common.noWorkFolder'),
    ...parts(language, 'head.folder', ['path']),
    ...group(['head.included']),
  ];
}

const column = (rows, key) => (rows ?? []).map(row => row[key]);
const flags = (rows, test) => (rows ?? []).map(row => Number(test(row)));
function headArgs(session, language, table) {
  const doc = (key, params) => docLabel(language, key, params);
  const pending = (session.queue ?? []).length;
  return [session.title, Boolean(session.noFolder), session.projectPath,
    doc('head.times', { created: ts.time(session.createdAt), updated: ts.time(session.updatedAt),
      count: session.turns.length.toLocaleString(core.uiLocale(language)) }),
    doc('head.exported', { time: ts.time(now.toISOString()) }),
    doc('head.excluded', { pending: pending ? doc('head.pending', { count: pending }) : '' }), table];
}

function turnArgs(session, turn, index, language, table) {
  const doc = (key, params) => docLabel(language, key, params);
  const loc = core.uiLocale(language);
  const show = text => asyncReplyDisplay(text, language);
  const { handoff, delivery, attachments, steers, approvals, report, changes, resultFiles, usage } = turn;
  const [before, after] = handoff ? parts(language, 'handoff', ['engines'],
    { chars: handoff.chars.toLocaleString(loc) }) : ['', ''];
  const rows = (approvals ?? []).flatMap(item => {
    const status = approvalStatuses.indexOf(item.status);
    if (item.kind !== 'question') {
      return [{ kind: item.kind === 'command' ? 1 : 2, status, text: item.command ?? '', hasAnswer: 0, answer: '' }];
    }
    return (item.questions ?? []).map(({ question }) => {
      const answer = item.answers?.[question];
      return { kind: 0, status, text: question, hasAnswer: Number(answer != null), answer: answer ?? '' };
    });
  });
  const delegations = session.delegations ?? [];
  const compactions = session.compactions ?? [];
  return [
    doc('request', { n: index + 1, time: ts.time(turn.createdAt) }),
    turn.execution?.engine ?? session.engine ?? '', turn.execution?.model ?? '', Number(language === 'en'),
    Boolean(handoff), handoff?.from ?? [], before, after,
    delivery ? doc('delivery', { count: delivery.delegationIds.length }) : '',
    turn.prompt, show(turn.prompt),
    column(attachments, 'name'), column(attachments, 'path'), flags(attachments, file => file.mode === 'copy'),
    (steers ?? []).map(steer => ts.time(steer.createdAt)), (steers ?? []).map(steer => show(steer.text)),
    column(rows, 'kind'), column(rows, 'status'), column(rows, 'text'), column(rows, 'hasAnswer'), column(rows, 'answer'),
    turnStatuses.indexOf(turn.status), Boolean(turn.completedAt), ts.time(turn.completedAt), turn.reply, turn.error ?? '',
    report?.verified ?? [], report?.unverified ?? [], report?.remaining ?? [],
    column(changes, 'path'), column(changes, 'kind'), column(changes, 'added'), column(changes, 'removed'),
    turn.changesDropped ? doc('changesMore', { count: turn.changesDropped }) : '',
    column(resultFiles, 'path'), flags(resultFiles, file => file.source === 'changed'), turn.id,
    column(delegations, 'turnId'), column(delegations, 'engine'), column(delegations, 'model'),
    delegations.map(item => resultText.in(language, 'result.deleg.mode.' + item.mode)),
    delegations.map(item => delegationStatuses.indexOf(item.status)), delegations.map(item => taskOf(item) ?? item.task),
    usage ? doc('usage', { input: usage.inputTokens.toLocaleString(loc), output: usage.outputTokens.toLocaleString(loc) }) : '',
    column(compactions, 'afterTurnId'), compactions.map(item => ts.time(item.createdAt)),
    flags(compactions, item => item.trigger === 'auto'), column(compactions, 'status'), table,
  ];
}

function suite(test, m) {
  const [kind, a, b, c] = test;
  if (kind === 'first') return { args: [a, b], answer: m.firstLine(a, b) };
  if (kind === 'block') return { args: [a], answer: m.block(a) };
  if (kind === 'code') return { args: [a], answer: m.code(a) };
  if (kind === 'join') return { args: [a], answer: m.finish(a) };
  if (kind === 'name') return { args: [a, m.time(now.toISOString()), docLabel(b, 'fileFallback')],
    answer: m.sessionExportName({ title: a }, now, b) };
  if (kind === 'reply') {
    const t = { id: 't', status: turnStatuses[b], prompt: '', reply: a };
    const replyApi = m === ts ? rawReply : specReply;
    return { args: [b, a], answer: b <= 2 ? replyApi.visibleReply(a, true) : replyApi.splitReply(a).body };
  }
  if (kind === 'results') {
    const changed = new Set(b);
    return { args: [a, b], answer: a.map((path, index) => ({ path, index })).filter(file => !changed.has(file.path)).map(file => file.index) };
  }
  const table = labels(b);
  if (kind === 'head') return { args: headArgs(a, b, table), answer: serialized(m.head(a, now, b)) };
  if (kind === 'memories') return { args: [a, table], answer: serialized(m.memorySection(a, b)) };
  if (kind === 'turn' || kind === 'mismatch') {
    const args = turnArgs(a, a.turns[c], c, b, table);
    if (kind === 'mismatch') {
      args[test[4]] = ['extra', 'length'].map(() => [13, 35].includes(test[4]) ? 1 : 'extra');
      return { args, answer: '' };
    }
    return { args, answer: serialized(['---', '', ...m.turnSection(a, a.turns[c], c, b, taskOf)]) };
  }
  if (kind === 'document') {
    return { args: [headArgs(a, b, table), a.turns.map((turn, index) => turnArgs(a, turn, index, b, table)), [c, table]],
      answer: m.sessionMarkdown(a, now, c, b, taskOf) };
  }
  throw new Error(kind);
}

const rawReply = replies(false);
const specReply = replies(true);
const wire = arg => Array.isArray(arg) ? [arg.length, ...arg.flatMap(wire)] :
  [typeof arg === 'string' ? Buffer.from(arg).toString('hex') || '-' : Number(arg)];
const tests = JSON.parse(readFileSync(fixturesPath, 'utf8'));
const commands = [];
const answers = [];
for (const test of tests) {
  const raw = suite(test, ts);
  const port = suite(test, spec);
  const tag = test[0] === 'mismatch' ? 'turn' : test[0];
  const tokens = tag === 'document' ? [
    ...port.args[0].flatMap(wire),
    port.args[1].length, ...port.args[1].flatMap(args => args.flatMap(wire)),
    ...port.args[2].flatMap(wire),
  ] : port.args.flatMap(wire);
  commands.push([tag, ...tokens].join(' '));
  answers.push({ raw: raw.answer, spec: port.answer });
}
writeFileSync(wirePath, commands.join('\n') + '\n');
writeFileSync(expectedPath, JSON.stringify(answers));
