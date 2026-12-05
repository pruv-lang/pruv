import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const [tree, seed, randomCount] = process.argv.slice(2);
const source = readFileSync(join(tree, 'src/backend/session-preview.ts'), 'utf8');
const executable = text => text.split(/\r?\n/)
  .filter(line => line.trim() && !/^\s*(?:\/\/|\/\*|\*)/.test(line))
  .map(line => line.replace(/; \/\/.*$/, ';'));
const pinned = [
  "function keyed(previewKind: RowPreviewKind, previewI18n: WireText): RowPreview {",
  "  return { preview: wireKo(previewI18n).replace(/: $/, ''), previewI18n, previewKind };",
  "}",
  "function toolKey(item: NonNullable<Turn['activity']>[number]): WireKey | undefined {",
  "  if (item.kind === 'command') return item.action === 'read' ? 'wireWork.rowPreview.read' : item.action === 'search' ? 'wireWork.rowPreview.search' : item.action === 'list' ? 'wireWork.rowPreview.list' : 'wireWork.rowPreview.command';",
  "  if (item.kind === 'file-change') return 'wireWork.rowPreview.fileChange';",
  "  if (item.kind === 'web-search') return 'wireWork.rowPreview.webSearch';",
  "  if (item.kind === 'image') return 'wireWork.rowPreview.image';",
  "  if (item.kind === 'tool') return 'wireWork.rowPreview.tool';",
  "  return undefined;",
  "}",
  "function runningPreview(turn: Turn): RowPreview {",
  "  let earliest: NonNullable<Turn['approvals']>[number] | undefined;",
  "  for (const item of turn.approvals ?? []) if (item.status === 'pending' && (!earliest || item.createdAt < earliest.createdAt)) earliest = item;",
  "  if (earliest) return earliest.kind === 'question' ? keyed('question', wire('wireWork.rowPreview.question')) : keyed('approval', wire('wireWork.rowPreview.approval'));",
  "  const activity = turn.activity ?? [];",
  "  let agents = 0;",
  "  let lastAgent: (typeof activity)[number] | undefined;",
  "  for (const item of activity) if (item.kind === 'agent' && item.status === 'running') { agents += 1; lastAgent = item; }",
  "  if (lastAgent) {",
  "    const title = firstLine(lastAgent.title, 60);",
  "    if (lastAgent.titleI18n) return agents === 1 ? { preview: title, previewI18n: lastAgent.titleI18n, previewKind: 'sub' } : keyed('sub', wire('wireWork.rowPreview.subCount', { n: agents }));",
  "    return agents === 1 ? keyed('sub', wire('wireWork.rowPreview.subOne', { title })) : keyed('sub', wire('wireWork.rowPreview.subMany', { n: agents, title }));",
  "  }",
  "  for (let index = activity.length - 1; index >= 0; index -= 1) {",
  "    const item = activity[index];",
  "    if (item.status !== 'running') continue;",
  "    const key = toolKey(item);",
  "    if (!key) continue;",
  "    if (item.titleI18n) return { preview: firstLine(item.title, 60), previewI18n: item.titleI18n, previewKind: 'tool' };",
  "    return keyed('tool', { key, args: { detail: firstLine(item.title, 60) } });",
  "  }",
  "  const progress = firstLine(turn.progress, 120);",
  "  if (progress) return { preview: progress, ...(turn.progressI18n ? { previewI18n: turn.progressI18n } : {}), previewKind: 'progress' };",
  "  return keyed('working', wire('wireWork.rowPreview.working'));",
  "}",
  "export function previewOf(session: Session, attention: AttentionItem[]): RowPreview {",
  "  const turn = session.turns.at(-1);",
  "  if (!turn) return { preview: session.terminal?.lastPrompt ? firstLine(session.terminal.lastPrompt, 120) : '', previewKind: 'prompt' };",
  "  const streaming = turn.status === 'running' || turn.status === 'stopping' || turn.status === 'waiting-approval';",
  "  const reply = firstLine(displayText(turnDisplay(turn, streaming)).split('\\n').filter(line => !/^\\s*(`{3,}|~{3,})/.test(line)).join('\\n'), 120);",
  "  if (turn.status === 'waiting-approval') return attention.some(item => item.kind === 'question') ? keyed('question', wire('wireWork.rowPreview.question')) : keyed('approval', wire('wireWork.rowPreview.approval'));",
  "  if (turn.status === 'failed') {",
  "    const error = firstLine(turn.error, 120);",
  "    return error ? { preview: error, previewKind: 'failed' } : keyed('failed', wire('wireWork.rowPreview.failed'));",
  "  }",
  "  if (reply) return { preview: reply, previewKind: 'reply' };",
  "  if (turn.status === 'running') return runningPreview(turn);",
  "  if (turn.status === 'stopping') return keyed('stopping', wire('wireWork.rowPreview.stopping'));",
  "  if (turn.status === 'interrupted') return keyed('interrupted', wire('wireWork.rowPreview.interrupted'));",
  "  if (turn.status === 'unknown') return keyed('unknown', wire('wireWork.rowPreview.unknown'));",
  "  return { preview: '', previewKind: 'reply' };",
  "}",
  "function worktreeOriginOf(session: Session, record: Pick<WorktreeRecord, 'projectId' | 'sourceRoot'> | undefined, projects: ReadonlyMap<string, Project>): string | null | undefined {",
  "  if (!session.worktreeId) return undefined;",
  "  if (record?.projectId && projects.has(record.projectId)) return record.projectId;",
  "  const root = record?.sourceRoot;",
  "  let best: Project | undefined;",
  "  if (root) for (const project of projects.values()) if (withinPath(project.path, root) && (!best || project.path.length > best.path.length)) best = project;",
  "  return best?.id ?? null;",
  "}",
  "export function remoteRowTail(session: Session, attention: AttentionItem[], record?: Pick<WorktreeRecord, 'projectId' | 'sourceRoot'>, projects: ReadonlyMap<string, Project> = new Map()): RowPreview & { browserWait?: true; worktreeOriginProjectId?: string | null } {",
  "  const origin = worktreeOriginOf(session, record, projects);",
  "  return { ...(attention.some(item => item.kind === 'browser-wait') ? { browserWait: true as const } : {}), ...(origin !== undefined ? { worktreeOriginProjectId: origin } : {}), ...previewOf(session, attention) };",
  "}"
];
const lines = executable(source.slice(source.indexOf('function keyed')));
assert.deepEqual(lines, pinned);
const ts = lines.join('\n');

const js = ts
  .replace(': RowPreviewKind, previewI18n: WireText): RowPreview', ', previewI18n)')
  .replace("(item: NonNullable<Turn['activity']>[number]): WireKey | undefined", '(item)')
  .replace('(turn: Turn): RowPreview', '(turn)')
  .replace("let earliest: NonNullable<Turn['approvals']>[number] | undefined;", 'let earliest;')
  .replace('let lastAgent: (typeof activity)[number] | undefined;', 'let lastAgent;')
  .replace('export function previewOf(session: Session, attention: AttentionItem[]): RowPreview', 'function previewOf(session, attention)')
  .replace(/function worktreeOriginOf.* \{/, 'function worktreeOriginOf(session, record, projects) {')
  .replace('let best: Project | undefined;', 'let best;')
  .replace(/export function remoteRowTail.* \{/, 'function remoteRowTail(session, attention, record, projects = new Map()) {')
  .replace('true as const', 'true');

function excerpt(start, stop, result) {
  const lo = js.indexOf(start);
  const hi = js.indexOf(stop, lo);
  assert(lo >= 0 && hi > lo);
  return js.slice(lo, hi) + 'return ' + result + ';';
}

const oracle = new Function('wire', 'wireKo', 'firstLine', 'turnDisplay', 'displayText', 'withinPath',
  js + '\nreturn {keyed, toolKey, runningPreview, previewOf, remoteRowTail, worktreeOriginOf,' +
  'earliest(turn) {' + excerpt('let earliest;', '  if (earliest)', 'earliest?.id ?? -1') + '},' +
  'agents(turn) {' + excerpt('const activity =', '  if (lastAgent)', '[agents, lastAgent?.id ?? -1]') + '},' +
  'streaming(turn) {' + excerpt('const streaming =', '  const reply =', 'streaming') + '},' +
  'drop(turn) { const streaming = false; ' +
    excerpt('const reply =', "  if (turn.status === 'waiting-approval')", 'reply') + '}};'
)(
  key => ({key}),
  ({key}) => key,
  text => text ?? '',
  turn => turn.reply ?? '',
  text => text,
  path => path.startsWith('1'),
);

const kinds = ['command', 'file-change', 'web-search', 'image', 'tool', 'agent', 'other'];
const actions = ['read', 'search', 'list', 'other'];
const statuses = ['running', 'stopping', 'waiting-approval', 'failed', 'interrupted', 'unknown', 'completed'];
const attention = ['question', 'browser-wait', 'other'];
const toolKeys = [undefined, 'read', 'search', 'list', 'command', 'fileChange', 'webSearch', 'image', 'tool'];
const keyOf = row => row.previewI18n?.key.split('.').at(-1);
const cases = [];
const hex = value => Buffer.from(value, 'utf8').toString('hex') || '-';
function encode(value) {
  if (Array.isArray(value)) return value.join(',');
  return typeof value === 'string' ? hex(value) : String(Number(value));
}
function add(op, args, oracleValue, specValue = oracleValue, kd = null) {
  const actual = encode(oracleValue);
  const expected = encode(specValue);
  assert(actual === expected || kd !== null, op);
  cases.push({ input: [op, ...args.map(encode)].join(' '), expected,
    difference: actual === expected ? null : kd });
}

function keyed(line) {
  add('keyed', [line], Buffer.byteLength(oracle.keyed('tool', {key: line}).preview));
}
function tool(kind, action) {
  const key = oracle.toolKey({kind: kinds[kind], action: actions[action]});
  add('tool', [kind, action], toolKeys.indexOf(key?.split('.').at(-1)));
}
function earliest(status, created) {
  const approvals = status.map((value, id) => ({id, status: value === 0 ? 'pending' : 'other', createdAt: created[id]}));
  let spec = -1;
  for (const item of approvals) {
    if (status.length === created.length && item.status === 'pending' && (spec === -1 ||
        Buffer.compare(Buffer.from(item.createdAt), Buffer.from(created[spec])) < 0)) spec = item.id;
  }
  const chosen = status.length === created.length ? oracle.earliest({approvals}) : -1;
  add('earliest', [status.length, ...status, ...created], chosen, spec, 'UTF-8 vs UTF-16 approval order');
}
function activityCases(kind, status) {
  const activity = kind.map((value, id) => ({id, kind: kinds[value],
    status: status[id] === 0 ? 'running' : 'other', title: String(id)}));
  const paired = kind.length === status.length;
  add('agents', [kind.length, ...kind, ...status], paired ? oracle.agents({activity}) : [0, -1]);
  const row = oracle.runningPreview({activity: activity.filter(item => item.kind !== 'agent')});
  const index = row.previewKind === 'tool' ? Number(row.previewI18n.args.detail) : -1;
  add('last', [kind.length, ...kind, ...status], paired ? index : -1);
}
function running(hasApproval, question, count, agentI18n, toolCode, toolI18n, progress) {
  const approvals = hasApproval ? [{status: 'pending', kind: question ? 'question' : 'other'}] : [];
  const activity = Array.from({length: count}, () => ({kind: 'agent', status: 'running',
    title: '', titleI18n: agentI18n ? {key: 'agentTitle'} : undefined}));
  if (toolCode) activity.push({kind: kinds[toolCode <= 4 ? 0 : toolCode - 4],
    action: actions[toolCode - 1], status: 'running',
    titleI18n: toolI18n ? {key: 'toolTitle'} : undefined});
  const row = oracle.runningPreview({approvals, activity, progress: progress ? 'working' : ''});
  const key = keyOf(row);
  const code = row.previewKind === 'progress' ? 8 :
    (toolKeys.includes(key) && row.previewKind === 'tool' ? 7 :
      ['question', 'approval', 'agentTitle', 'subCount', 'subOne', 'subMany',
       'toolTitle', null, null, 'working'].indexOf(key));
  assert(code >= 0, JSON.stringify(row));
  add('running', [hasApproval, question, count, agentI18n, toolCode, toolI18n, progress], code);
}
function drop(reply) {
  const asciiFence = /^[\x09\x0b-\x0d ]*(?:\x60{3}|~{3})/;
  const spec = reply.split('\n').filter(line => !asciiFence.test(line)).join('\n');
  add('drop', [reply], oracle.drop({reply}), spec, 'Unicode fence whitespace');
}
function preview(hasTurn, status, hasReply, hasError, question) {
  const turn = {status: statuses[status], reply: hasReply ? 'reply' : '', error: hasError ? 'error' : ''};
  const row = oracle.previewOf({turns: hasTurn ? [turn] : []}, question ? [{kind: 'question'}] : []);
  const code = {prompt: 0, question: 1, approval: 2, failed: row.previewI18n ? 4 : 3,
    reply: row.preview ? 5 : 10, working: 6, stopping: 7, interrupted: 8, unknown: 9}[row.previewKind];
  assert(code !== undefined);
  add('preview', [hasTurn, status, hasReply, hasError, question], code);
}
function has(items, code) {
  const mapped = items.map(kind => ({kind: attention[kind]}));
  const session = {turns: [{status: 'waiting-approval'}]};
  const row = oracle.remoteRowTail(session, mapped);
  const expected = code === 0 ? row.previewKind === 'question' :
    code === 1 ? Boolean(row.browserWait) : items.includes(code);
  add('attention', [code, ...items], expected);
}
function projects(contain, lengths, paths) {
  const map = new Map(contain.map((value, i) => [String(i), {
    id: String(i), path: (value === 1 ? '1' : '0') + (paths?.[i] ?? 'x'.repeat(lengths[i] - 1)),
  }]));
  const result = oracle.worktreeOriginOf({worktreeId: 'w'}, {sourceRoot: 'root'}, map);
  return result === null ? -1 : Number(result);
}
function deepest(contain, lengths, paths) {
  const best = contain.length === lengths.length ? projects(contain, lengths, paths) : -1;
  add('deepest', [contain.length, ...contain, ...lengths], best);
}
function origin(worktree, registered, root, best) {
  const map = new Map();
  if (registered) map.set('record', {id: 'record', path: '0'});
  if (best >= 0) map.set('best', {id: 'best', path: '1'});
  const result = oracle.worktreeOriginOf({worktreeId: worktree ? 'w' : ''},
    {projectId: 'record', sourceRoot: root ? 'root' : ''}, map);
  add('origin', [worktree, registered, root, best], [undefined, 'record', 'best', null].indexOf(result));
}

const bools = [false, true];
for (const line of ['', ':', ' ', ': ', ': : ', '한🙂: ', 'a: \n', 'a:  ', 'a: \r\n']) keyed(line);
for (let kind = -1; kind <= 7; kind++) for (let action = -1; action <= 4; action++) tool(kind, action);
for (const [s, x] of [[[], []], [[1], ['a']], [[0], []], [[], ['']],
  [[0, 0], ['a', 'a']], [[0, 0], ['a', '']], [[0, 0], ['aa', 'a']],
  [[0, 0], ['🙂', '\ue000']], [[0, 0], ['\uffff', '𐐀']], [[1, 0, 0], ['', 'b', 'a']]]) earliest(s, x);
for (const [k, s] of [[[], []], [[5], []], [[5, 4, 6, 5], [0, 0, 0, 0]],
  [[4, 3, 6], [0, 1, 0]], [[0, 5, 2], [1, 1, 1]], [[0, 1, 2], [0, 0, 0]]]) activityCases(k, s);
for (const a of bools) for (const q of bools) for (const n of [0, 1, 2])
  for (const ai of bools) for (const t of [0, 1, 8]) for (const ti of bools)
    for (const p of bools) running(a, q, n, ai, t, ti, p);
for (let status = -1; status <= 7; status++) {
  add('streaming', [status], oracle.streaming({status: statuses[status]}));
  for (const turn of bools) for (const reply of bools) for (const error of bools)
    for (const question of bools) preview(turn, status, reply, error, question);
}
for (const reply of ['', '\n', '\n\n', 'a\n', '\na', '~~', '~~~', '~~~~x\r\n\ntext',
  '~~~\n', '\n~~~', '~~~\n~~~', 'a\n~~~\nb', '\t\v\f\r ~~~\na', 'a~~~', '~~\x60',
  '\u00a0~~~\na', '\ufeff\x60\x60\x60', '\u2003~~~\n', '\u0085~~~', '🙂\n한\n\x60\x60\x60x\n']) drop(reply);
for (const items of [[], [0], [1], [2], [2, 1, 0]]) for (const code of [0, 1, 2, 3]) has(items, code);
for (const [c, l] of [[[], []], [[1], []], [[0], [1]], [[1, 1], [1, 1]],
  [[1, 0, 1], [1, 10, 2]]]) deepest(c, l);
const paths = ['한zz', '🙂𐐀'];
deepest([1, 1], paths.map(path => path.length + 1), paths);
for (const w of bools) for (const r of bools) for (const h of bools) for (const b of [-1, 0, 2]) origin(w, r, h, b);

let state = Number(seed) >>> 0;
const next = max => {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % max;
};
const pick = xs => xs[next(xs.length)];
const list = (n, fn) => Array.from({length: n}, fn);
const word = () => list(next(8), () => pick(['a', 'b', '7', '한', '🙂', '\ue000'])).join('');
for (let i = 0; i < Number(randomCount); i++) {
  const n = next(16);
  const b = () => Boolean(next(2));
  keyed(word() + pick(['', ': ', ':', '\n']));
  tool(next(7), next(4));
  earliest(list(n, () => next(2)), list(n, word));
  activityCases(list(n, () => next(7)), list(n, () => next(2)));
  running(b(), b(), next(4), b(), next(9), b(), b());
  const status = next(statuses.length);
  add('streaming', [status], oracle.streaming({status: statuses[status]}));
  drop(list(n, () => pick(['', ' ', '\t', '\u202f']) + pick(['~~~', '\x60\x60\x60', '~', word()])).join('\n'));
  preview(b(), status, b(), b(), b());
  has(list(n, () => next(3)), next(4));
  deepest(list(n, () => next(3)), list(n, () => next(16) + 1));
  origin(b(), b(), b(), next(5) - 1);
}
for (const kd of ['UTF-8 vs UTF-16 approval order', 'Unicode fence whitespace']) {
  assert(cases.some(row => row.difference === kd), kd);
}
process.stdout.write(JSON.stringify(cases));
