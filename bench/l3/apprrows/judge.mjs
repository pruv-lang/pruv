// LMAP-XK output judge. Usage: node judge.mjs <lair copy dir or ""> <seed> <random> -> JSON [{input, expected, fixed}].
// The oracle is Lair src/logic/approval-rows.ts at dc75b4738; every evaluated line is asserted first.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';

const [copy, seed, random] = process.argv.slice(2);
const path = 'src/logic/approval-rows.ts';
const repo = process.env.LAIR_REPO || join(homedir(), 'Projects/lair');
const actual = (copy ? readFileSync(join(copy, path), 'utf8')
  : execFileSync('git', ['-C', repo, 'show', 'dc75b4738:' + path], { encoding: 'utf8' })).split(/\r?\n/);

const blocks = [
  [7, `export const TOOL_KINDS = new Set<Activity['kind']>(['command', 'file-change', 'tool', 'web-search', 'image', 'agent']);`],
  [16, `export function approvalRowIndex(activity: readonly Activity[] | undefined, approvals: readonly Approval[] | undefined): ApprovalRowIndex {
  const toolIds = new Set<string>();
  for (const entry of activity ?? []) if (TOOL_KINDS.has(entry.kind)) toolIds.add(entry.id);
  const lastByItem = new Map<string, Approval>();
  for (const approval of approvals ?? []) if (approval.itemId) lastByItem.set(approval.itemId, approval);
  return { toolIds, lastByItem };
}`],
  [25, `export function approvalShownInRow(index: ApprovalRowIndex, approval: Approval): boolean {
  if (!approval.itemId) return false;
  if (!index.toolIds.has(approval.itemId)) return false;
  return index.lastByItem.get(approval.itemId) === approval;
}`],
  [32, `export function unlistedAutoApprovals(turn: Pick<Turn, 'activity' | 'approvals'>): Approval[] {
  const approvals = turn.approvals ?? [];
  const candidates = approvals.filter(approval => approval.auto && approval.status === 'accepted');
  // 후보가 없으면 활동 색인을 만들지 않는다(자동 허용이 없는 요청이 대부분이다).
  if (!candidates.length) return candidates;
  const index = approvalRowIndex(turn.activity, approvals);
  return candidates.filter(approval => !approvalShownInRow(index, approval));
}`],
];
const js = blocks.map(([start, expected]) => {
  const lines = expected.split('\n');
  for (const [offset, line] of lines.entries()) assert.equal(actual[start + offset - 1], line, `Lair line ${start + offset}`);
  return lines.join('\n');
}).join('\n')
  .replaceAll('export ', '')
  .replace(/new (Set|Map)<[^>]+>/g, 'new $1')
  .replace('activity: readonly Activity[] | undefined, approvals: readonly Approval[] | undefined): ApprovalRowIndex', 'activity, approvals)')
  .replace('index: ApprovalRowIndex, approval: Approval): boolean', 'index, approval)')
  .replace("turn: Pick<Turn, 'activity' | 'approvals'>): Approval[]", 'turn)');
const { TOOL_KINDS, approvalRowIndex, approvalShownInRow, unlistedAutoApprovals } =
  Function(js + '\nreturn { TOOL_KINDS, approvalRowIndex, approvalShownInRow, unlistedAutoApprovals };')();

const KINDS = ['note', 'reasoning', 'plan', 'command', 'file-change', 'tool', 'web-search', 'image', 'agent', 'notice'];
const STATUSES = ['pending', 'accepted', 'declined', 'expired'];
const hex = s => 'x' + Buffer.from(s ?? '').toString('hex');
const out = [];
let fixed = true;
// input: `K <kind>` or `L <n> (<kind> <id>)* <m> (<id> <auto> <status>)*`
const addKind = k => out.push({ input: `K ${k}`, expected: String(TOOL_KINDS.has(KINDS[k]) ? 1 : 0), fixed });
function add(activity, approvals) {
  const index = approvalRowIndex(activity, approvals);
  const kept = unlistedAutoApprovals({ activity, approvals }).map(a => approvals.indexOf(a));
  const shown = approvals.map(a => approvalShownInRow(index, a) ? '1' : '0').join('');
  const input = ['L', activity.length, ...activity.flatMap(a => [KINDS.indexOf(a.kind), hex(a.id)]),
    approvals.length, ...approvals.flatMap(a => [hex(a.itemId), a.auto ? 1 : 0, STATUSES.indexOf(a.status)])].join(' ');
  out.push({ input, expected: `u${kept.join(',')};s${shown}`, fixed });
}
const act = (kind, id) => ({ id, kind });
// Each element is its own object, as approvals read from JSON are.
const appr = (itemId, auto = true, status = 'accepted') => ({ ...(itemId === undefined ? {} : { itemId }), ...(auto ? { auto: true } : {}), status });

KINDS.forEach((_, k) => addKind(k));
add([], []);
add([act('command', 'a')], []);
add([], [appr('a')]);
add([], [appr(undefined)]);
add([act('command', 'a')], [appr(undefined, false, 'pending')]);
add([act('command', 'a')], [appr('a', false), appr(undefined, false), appr('b', false, 'expired')]);
for (const kind of KINDS) {
  add([act(kind, 'a')], [appr('a')]);
  add([act(kind, 'a')], [appr('a'), appr('a')]);
}
for (const status of STATUSES) for (const auto of [false, true]) for (const id of [undefined, '', 'tool', 'note', 'none']) {
  const activity = [act('tool', 'tool'), act('note', 'note')];
  add(activity, [appr(id, auto, status)]);
  add(activity, [appr(id), appr(id, auto, status)]);
  add(activity, [appr(id, auto, status), appr(id)]);
}
const odd = [...Array.from({ length: 32 }, (_, c) => String.fromCharCode(c)), '"', '\\', ' ', ' ', '😀', '𝔘'];
for (const c of odd) for (const id of [c, 'a' + c + 'b', c + c]) {
  add([act('command', id)], [appr(id), appr(id + 'x'), appr(id)]);
  add([act('command', id + 'x'), act('plan', id)], [appr(id)]);
}
for (const [first, second] of [['note', 'tool'], ['tool', 'note'], ['tool', 'image'], ['plan', 'notice']]) {
  add([act(first, 'd'), act(second, 'd')], [appr('d')]);
}
const same = [act('agent', 's')];
add(same, [appr('s'), appr('s', false, 'declined'), appr('s')]);
add(same, [appr('s'), appr('s'), appr('s', false, 'pending')]);
add(same, [appr('s', false), appr('s'), appr('s', false)]);
add([act('tool', '')], [appr(''), appr(undefined)]);
for (const n of [1, 2, 17, 200]) {
  add(Array.from({ length: n }, (_, i) => act('tool', 'i' + i)), Array.from({ length: n }, (_, i) => appr('i' + (i % 7), i % 3 !== 0)));
}

fixed = false;
let state = (Number(seed) >>> 0) || 1;
const below = n => { state ^= state << 13; state >>>= 0; state ^= state >>> 17; state ^= state << 5; state >>>= 0; return state % n; };
const IDS = ['a', 'b', 'c', 'd', '', 'ab', '한', 'a\u0000', '😀'];
for (let r = 0; r < Number(random); r++) {
  const activity = Array.from({ length: below(7) }, () => act(KINDS[below(KINDS.length)], IDS[below(IDS.length)]));
  const approvals = Array.from({ length: below(8) }, () => appr(below(6) === 0 ? undefined : IDS[below(IDS.length)],
    below(4) !== 0, below(2) === 0 ? 'accepted' : STATUSES[below(4)]));
  add(activity, approvals);
}
process.stdout.write(JSON.stringify(out));
