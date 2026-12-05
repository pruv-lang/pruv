import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';

const [copy, seed, rounds] = process.argv.slice(2);
const path = 'src/logic/approval-rows.ts';
const actual = (copy ? readFileSync(join(copy, path), 'utf8')
  : execFileSync('git', ['-C', join(homedir(), 'Projects/lair'), 'show', '2572645e:' + path], { encoding: 'utf8' }))
  .split(/\r?\n/);

// Verify the exact Lair lines before erasing the type annotations.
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
}`]
];
const js = blocks.map(([start, expected]) => {
  const lines = expected.split('\n');
  for (const [offset, line] of lines.entries()) {
    assert.equal(actual[start + offset - 1], line, `Lair line ${start + offset}`);
  }
  return actual.slice(start - 1, start - 1 + lines.length).join('\n');
}).join('\n')
  .replaceAll('export ', '')
  .replace(/new (Set|Map)<[^>]+>/g, 'new $1')
  .replace('activity: readonly Activity[] | undefined, approvals: readonly Approval[] | undefined): ApprovalRowIndex', 'activity, approvals)')
  .replace('index: ApprovalRowIndex, approval: Approval): boolean', 'index, approval)')
  .replace("turn: Pick<Turn, 'activity' | 'approvals'>): Approval[]", 'turn)');
const { TOOL_KINDS, approvalRowIndex, approvalShownInRow, unlistedAutoApprovals } =
  Function(js + '\nreturn { TOOL_KINDS, approvalRowIndex, approvalShownInRow, unlistedAutoApprovals };')();

const kinds = ['note', 'reasoning', 'plan', 'command', 'file-change', 'tool',
  'web-search', 'image', 'agent', 'notice'];
const fixtures = [];
const add = (input, expected) => fixtures.push({ input, expected: String(expected) });
const bit = value => value ? 1 : 0;
const hex = value => Buffer.from(value ?? '').toString('hex') || '-';
function indices(all, subset) {
  return subset.map(value => {
    const index = all.indexOf(value);
    assert(index >= 0, 'Lair returned an approval outside the input array');
    return index;
  }).join(',') || '-';
}
const approval = (itemId, auto = true, status = 'accepted') => ({ itemId, auto, status });
const activity = (id, kind = 'tool') => ({ id, kind });

for (const code of ['-9223372036854775808', -1, ...kinds.keys(), 10, '9223372036854775807']) {
  add(`kind ${code}`, bit(TOOL_KINDS.has(kinds[Number(code)])));
}
for (const has of [false, true]) {
  for (const inTools of [false, true]) {
    for (const [last, index] of [[-1, 0], [0, 0], [1, 0], [0, 1],
      ['9223372036854775807', '9223372036854775807']]) {
      const row = approval(has ? 'x' : '');
      const table = {
        toolIds: new Set(inTools ? [row.itemId] : []),
        lastByItem: new Map([[row.itemId, last === index ? row : { ...row }]]),
      };
      add(`shown ${bit(has)} ${bit(inTools)} ${last} ${index}`,
        bit(approvalShownInRow(table, row)));
    }
  }
}

function turn(activities, approvals) {
  const a = activities ?? [];
  const p = approvals ?? [];
  const flags = p.flatMap(row => [bit(row.auto), bit(row.status === 'accepted')]);
  const act = a.flatMap(row => [hex(row.id), bit(TOOL_KINDS.has(row.kind))]);
  const items = p.flatMap((row, i) => [hex(row.itemId), ...flags.slice(2 * i, 2 * i + 2)]);
  const withoutItems = p.map(row => ({ ...row, itemId: undefined }));
  add(['candidates', p.length, ...flags].join(' '),
    indices(withoutItems, unlistedAutoApprovals({ approvals: withoutItems })));
  add(['unlisted', a.length, ...act, p.length, ...items].join(' '),
    indices(p, unlistedAutoApprovals({ activity: activities, approvals })));
  const table = approvalRowIndex(activities, approvals);
  for (const [index, row] of p.entries()) {
    add(`shown ${bit(row.itemId)} ${bit(table.toolIds.has(row.itemId))} ${p.indexOf(table.lastByItem.get(row.itemId))} ${index}`,
      bit(approvalShownInRow(table, row)));
  }
}
turn(undefined, undefined);
turn([activity('x')], [approval('x', false), approval('x', true, 'expired')]);
turn(undefined, [approval('x'), approval(undefined)]);
turn([activity('x')], [approval('x')]);
turn([activity('x')], [approval('x'), approval('x')]);
turn([activity('x')], [approval('x'), approval('x', false)]);
turn([activity('x')], [approval('x'), approval('x', true, 'expired')]);
turn([activity('x', 'note')], [approval('x')]);
turn([activity('x', 'note'), activity('x'), activity('x')], [approval('x')]);
turn([activity('')], [approval(''), approval(undefined)]);
turn([activity('é')], [approval('é'), approval('é')]);

let state = Number(seed) >>> 0;
function pick(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % n;
}
const ids = ['', 'a', 'b', '😀', '\0', 'a b', '__proto__'];
for (let i = 0; i < Number(rounds); i++) {
  const activities = Array.from({ length: pick(15) }, () => activity(ids[pick(ids.length)], kinds[pick(kinds.length)]));
  const approvals = Array.from({ length: pick(15) }, () =>
    approval(pick(5) ? ids[pick(ids.length)] : undefined, pick(2) === 1,
      ['accepted', 'expired', 'pending', 'rejected'][pick(4)]));
  turn(activities, approvals);
}
process.stdout.write(JSON.stringify(fixtures));
