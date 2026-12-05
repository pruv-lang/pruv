import assert from 'node:assert/strict';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

// Exact pinned source excerpts. Type-only imports are erased by Node.
const pieces = [
  [
    "src/backend/delegation-texts.ts",
    21,
    "export const TASK_PREVIEW_CHARS = 300;"
  ],
  [
    "src/backend/delegation-texts.ts",
    34,
    "export function runningTurnIdSet(active: Iterable<{ turnId?: string }>, exceptTurnId?: string): Set<string> {\n  const ids = new Set<string>();\n  for (const run of active) if (run.turnId && run.turnId !== exceptTurnId) ids.add(run.turnId);\n  return ids;\n}\n\n/** 대화별로 지금 위임 목록에 있는 위임 번호. 저장 계층의 pruneDelegationRecords 가 이 밖의 행을 지운다. */\nexport function keepDelegationIds(sessions: Iterable<Session>): Map<string, Set<string>> {\n  return new Map([...sessions].map(session => [session.id, new Set((session.delegations ?? []).map(item => item.id))] as const));\n}\n\n/** 위임에 있는 옮길 글. 없으면 undefined. 빈 글은 글로 세지 않는다. */\nfunction movableTexts(item: Delegation): DelegationTextRecord | undefined {\n  const out: DelegationTextRecord = {};\n  if (item.result) out.result = item.result;\n  if (item.partialResult) out.partialResult = item.partialResult;\n  if (item.activity?.length) out.activity = item.activity;\n  for (const attempt of item.write?.attempts ?? []) {\n    if (!attempt.reply && !attempt.partialReply) continue;\n    (out.attempts ??= {})[attempt.id] = { ...(attempt.reply ? { reply: attempt.reply } : {}), ...(attempt.partialReply ? { partialReply: attempt.partialReply } : {}) };\n  }\n  return out.result || out.partialResult || out.activity || out.attempts ? out : undefined;\n}\n\n/** 이 위임의 글을 옮겨도 되는가(설계 '옮기는 조건'). */\nfunction movable(item: Delegation, context: ArchiveContext): boolean {\n  if (item.status === 'running' || item.status === 'unknown' || deliveryPending(item) || item.mainApply?.state === 'scheduled') return false;\n  if (context.runningDelegationIds.has(item.id)) return false;\n  for (const turnId of [item.deliveredTurnId, item.correctionDeliveredTurnId]) if (turnId && context.runningTurnIds.has(turnId)) return false;\n  return true;\n}"
  ],
  [
    "src/backend/delegation-texts.ts",
    70,
    "export function archiveDelegations(session: Session, context: ArchiveContext): boolean {\n  if (context.temporary || context.storageError || !session.delegations?.length) return false;\n  const picked: Array<{ item: Delegation; texts?: DelegationTextRecord; task?: string }> = [];\n  for (const item of session.delegations) {\n    if (!movable(item, context)) continue;\n    const texts = movableTexts(item);\n    // 이미 지시문을 옮긴 위임의 task 는 미리보기라 다시 넣지 않는다.\n    const task = !item.archived?.task && item.task.length > TASK_PREVIEW_CHARS ? item.task : undefined;\n    if (texts || task !== undefined) picked.push({ item, ...(texts ? { texts } : {}), ...(task !== undefined ? { task } : {}) });\n  }\n  if (!picked.length) return false;\n  try {\n    // 이미 옮긴 위임에 글이 다시 생겼으면 앞서 보관한 글 위에 합쳐 덮어쓴다(INSERT OR REPLACE 가 앞 글을 잃지 않게).\n    // 옮길 글이 없으면(지시문만 옮김) delegation_texts 는 읽지도 쓰지도 않는다.\n    context.table.put(session.id, picked.map(({ item, texts, task }) => {\n      if (!texts) return { delegationId: item.id, ...(task !== undefined ? { task } : {}) };\n      const before = item.archived ? context.table.read(session.id, item.id) : undefined;\n      if (!before) return { delegationId: item.id, record: texts, ...(task !== undefined ? { task } : {}) };\n      // 후보 글은 후보마다 칸 단위로 합친다(같은 후보의 다른 칸을 잃지 않게).\n      const attempts = { ...before.attempts };\n      for (const [id, saved] of Object.entries(texts.attempts ?? {})) attempts[id] = { ...attempts[id], ...saved };\n      return { delegationId: item.id, record: { ...before, ...texts, ...(Object.keys(attempts).length ? { attempts } : {}) }, ...(task !== undefined ? { task } : {}) };\n    }));\n  } catch { return false; }\n  for (const { item, texts, task } of picked) {\n    item.archived = { at: context.now, ...(texts?.result || item.archived?.result ? { result: true as const } : {}), ...(texts?.partialResult || item.archived?.partialResult ? { partialResult: true as const } : {}),\n      ...(texts?.activity || item.archived?.activity ? { activity: true as const } : {}), ...(task !== undefined || item.archived?.task ? { task: true as const } : {}) };\n    if (task !== undefined) item.task = task.slice(0, TASK_PREVIEW_CHARS);\n    delete item.result;\n    delete item.partialResult;\n    delete item.activity;\n    for (const attempt of item.write?.attempts ?? []) { delete attempt.reply; delete attempt.partialReply; }\n  }\n  return true;\n}"
  ],
  [
    "src/backend/run-record.ts",
    38,
    "export function deliveryPending(item: Delegation): boolean {\n  // 보낸 글 취소가 없앤 요청이 시작한 위임은 결과를 모델에 보내지 않는다(docs/notes/settings-topics-send-cancel-2026-11-02.md N2).\n  if (item.deliveryCanceled) return false;\n  return !item.deliveredTurnId || (item.correctedAt !== undefined && item.correctionDeliveredTurnId === undefined);\n}"
  ]
];

const [input, work, action, output, lane = '1'] = process.argv.slice(2);
const generated = join(work, 'lair.ts');
const contractPath = 'src/shared/contracts.ts';
const storePath = 'src/backend/store.ts';
if (action === 'prepare') {
  const excerpts = pieces.map(([file, start, excerpt]) => {
    const lines = readFileSync(join(input, file), 'utf8').split('\n');
    excerpt.split('\n').forEach((line, i) => assert.equal(lines[start + i - 1], line, file + ':' + (start + i)));
    return excerpt;
  });
  const store = readFileSync(join(input, storePath), 'utf8').split('\n');
  assert.equal(store[6012], 'export interface DelegationTextRecord { result?: string; partialResult?: string; activity?: DelegationActivity[]; attempts?: Record<string, { reply?: string; partialReply?: string }> }');
  assert.equal(readFileSync(join(input, contractPath), 'utf8').split('\n')[637], '  delegations?: Delegation[];');
  mkdirSync(work, { recursive: true });
  writeFileSync(generated, excerpts.join('\n\n') + '\nexport { movable, movableTexts };\n');
}
const lair = await import(pathToFileURL(generated).href);
const worlds = JSON.parse(readFileSync(join(work, 'cases.json'), 'utf8'));
const answers = action === 'check' ? readFileSync(output, 'utf8').trimEnd().split('\n') : [];
const commands = [];
const status = ['running', 'completed', 'failed', 'timeout', 'stopped', 'interrupted', 'unknown'];
const fields = ['result', 'partialResult', 'activity', 'attempts'];
const marks = ['result', 'partialResult', 'activity', 'task'];
const cellFields = ['reply', 'partialReply'];
const bits = (keys, predicate) => keys.reduce((mask, key, i) => mask | (predicate(key) ? 1 << i : 0), 0);
const flags = row => bits([
  row.deliveryCanceled, row.correctedAt !== undefined, row.correctionDeliveredTurnId !== undefined,
  row.mainApply?.state === 'scheduled', row.archived?.task,
], Boolean);
const word = x => typeof x === 'string' ? Buffer.from(x).toString('hex') || '-' : Number(x);
const wire = x => Array.isArray(x) ? [x.length, ...x.map(word)] : [word(x)];
let cursor = 0;
let kd = 0;
function call(op, args, expected) {
  commands.push([op, ...args.flatMap(wire)].join(' '));
  if (action !== 'check') return expected;
  const line = answers[cursor++]?.split('|')[Number(lane)];
  assert.ok(line !== undefined, 'missing ' + op + ' response at ' + cursor);
  const got = line === '' ? [] : line.trim().split(/ +/).map(Number);
  if (expected !== undefined) assert.deepEqual(got, expected, op + ' at command ' + cursor);
  return got;
}
function offsets(rows) {
  let end = 0;
  return [0, ...rows.map(row => end += row.length)];
}
function preview(task) {
  const raw = task.slice(0, lair.TASK_PREVIEW_CHARS);
  const last = raw.charCodeAt(raw.length - 1);
  if (last >= 0xd800 && last <= 0xdbff) return raw.slice(0, -1);
  return raw;
}
function context(world, table) {
  return {
    runningDelegationIds: new Set(world.runningDelegations),
    runningTurnIds: lair.runningTurnIdSet(world.active, world.except),
    temporary: Boolean(world.temporary), storageError: Boolean(world.storageError),
    table, now: 'fixed time',
  };
}
function decodeKeep(encoded, sessions, ids) {
  const out = [];
  for (let i = 0; i < encoded.length;) {
    const row = encoded[i++];
    const count = encoded[i++];
    assert.ok(sessions[row] && count >= 0 && i + count <= encoded.length);
    out.push([sessions[row].id, encoded.slice(i, i + count).map(j => ids[j])]);
    i += count;
  }
  return out;
}
function archive(world) {
  const rows = world.rows;
  const attempts = rows.map(row => row.write?.attempts ?? []);
  const ctx = context(world, undefined);
  const rd = world.runningDelegations;
  const rt = [...ctx.runningTurnIds];
  const delivered = row => row.deliveredTurnId ?? '';
  const correction = row => row.correctionDeliveredTurnId ?? '';
  const activeIds = world.active.map(run => run.turnId ?? '');
  const turnRows = call('turns', [activeIds, world.except ?? ''],
    rt.map(id => activeIds.indexOf(id)));
  assert.deepEqual(turnRows.map(i => activeIds[i]), rt);

  const sessions = world.sessions;
  const memberships = sessions.map(s => (s.delegations ?? []).map(d => d.id));
  const flat = memberships.flat();
  const keep = lair.keepDelegationIds(sessions);
  const keepWire = [...keep].flatMap(([id, ids]) => {
    const first = sessions.findIndex(s => s.id === id);
    const last = sessions.findLastIndex(s => s.id === id);
    const base = offsets(memberships)[last];
    return [first, ids.size, ...Array.from(ids, d => base + memberships[last].indexOf(d))];
  });
  const kept = call('keep', [sessions.map(s => s.id), offsets(memberships), flat], keepWire);
  assert.deepEqual(decodeKeep(kept, sessions, flat), [...keep].map(([id, ids]) => [id, [...ids]]));

  const textRows = rows.map(lair.movableTexts);
  const movable = rows.map(row => {
    call('pending', [Boolean(row.deliveryCanceled), Boolean(row.deliveredTurnId),
      row.correctedAt !== undefined, row.correctionDeliveredTurnId !== undefined], [Number(lair.deliveryPending(row))]);
    const want = lair.movable(row, ctx);
    call('movable', [status.indexOf(row.status), flags(row), row.id, delivered(row), correction(row),
      rd, [...rt, '']], [Number(want)]);
    return want;
  });
  const starts = offsets(attempts);
  const all = attempts.flat();
  const taskOver = row => !row.archived?.task && row.task.length > lair.TASK_PREVIEW_CHARS;
  const expectedMasks = ctx.temporary || ctx.storageError ? [] : rows.map((row, i) =>
    movable[i] ? bits(fields, key => textRows[i]?.[key] !== undefined) | (taskOver(row) ? 16 : 0) : 0);
  const masks = call('pick', [ctx.temporary, ctx.storageError, rows.map(row => status.indexOf(row.status)),
    rows.map(flags), rows.map(row => row.id), rows.map(delivered), rows.map(correction),
    rows.map(row => row.result ?? ''), rows.map(row => row.partialResult ?? ''),
    rows.map(row => row.activity?.length ?? 0), starts, all.map(a => a.reply ?? ''),
    all.map(a => a.partialReply ?? ''), rows.map(row => row.task), rd, rt], expectedMasks);

  const actual = structuredClone(rows);
  const model = structuredClone(rows);
  const reads = [], puts = [], modelReads = [], modelPuts = [];
  const beforeFor = id => world.before[id];
  const changed = lair.archiveDelegations({ id: 'session', delegations: actual }, {
    ...ctx,
    table: {
      read(session, id) { reads.push([session, id]); return beforeFor(id); },
      put(session, items) {
        puts.push([session, items]);
        if (world.putFails) throw new Error('fixture put failure');
      },
    },
  });
  const items = [];
  for (const [i, row] of model.entries()) {
    const text = {};
    const att = attempts[i];
    for (const a of att) {
      const sample = lair.movableTexts({ write: { attempts: [a] } });
      const expected = bits(cellFields, key => sample?.attempts[a.id]?.[key] !== undefined);
      const [cell] = call('cell', [a.reply ?? '', a.partialReply ?? ''], [expected]);
      if (cell) {
        text.attempts ??= {};
        text.attempts[a.id] = {};
        cellFields.forEach((key, bit) => { if (cell & (1 << bit)) text.attempts[a.id][key] = a[key]; });
      }
    }
    const end = Buffer.byteLength(preview(row.task));
    const [byteEnd] = call('end', [row.task], [end]);
    const mask = masks[i] ?? 0;
    if (!mask) continue;
    fields.slice(0, 3).forEach((key, bit) => { if (mask & (1 << bit)) text[key] = row[key]; });
    const item = { delegationId: row.id };
    if (mask & 16) item.task = row.task;
    const wantRead = reads.some(([, id]) => id === row.id);
    const [read] = call('read', [mask, Boolean(row.archived)], [Number(wantRead)]);
    let before;
    if (read) {
      modelReads.push(['session', row.id]);
      before = beforeFor(row.id);
    }
    if (mask & 15) item.record = before ? merge(before, mask, att, text) : text;
    items.push(item);
    const prior = bits(marks, key => row.archived?.[key]);
    const wantMarks = bits(marks, key => world.putFails
      ? Boolean((expectedMasks[i] & (key === 'task' ? 16 : 1 << marks.indexOf(key))) || row.archived?.[key])
      : actual[i].archived?.[key]);
    const [mark] = call('marks', [mask, prior], [wantMarks]);
    if (world.putFails) continue;
    row.archived = { at: ctx.now };
    marks.forEach((key, bit) => { if (mark & (1 << bit)) row.archived[key] = true; });
    if (mask & 16) {
      row.task = Buffer.from(row.task).subarray(0, byteEnd).toString('utf8');
      if (actual[i].task !== row.task) {
        assert.equal(actual[i].task.slice(0, -1), row.task);
        assert.ok(/[\uD800-\uDBFF]$/.test(actual[i].task), 'KD-1 must end with an unpaired high surrogate');
        actual[i].task = row.task;
        kd++;
      }
    }
    fields.slice(0, 3).forEach(key => delete row[key]);
    for (const a of row.write?.attempts ?? []) cellFields.forEach(key => delete a[key]);
  }
  if (items.length) modelPuts.push(['session', items]);
  assert.deepEqual(modelReads, reads);
  assert.deepEqual(modelPuts, puts);
  assert.deepEqual(model, actual);
  assert.equal(items.length > 0 && !world.putFails, changed);
}

function merge(before, mask, attempts, text) {
  const beforeCells = Object.entries(before.attempts ?? {});
  const last = new Map();
  attempts.forEach((a, i) => { if (a.reply || a.partialReply) last.set(a.id, i); });
  const ids = [...new Set([...beforeCells.map(([id]) => id), ...last.keys()])];
  const choose = (newValue, oldValue) => newValue !== undefined ? 2 : oldValue !== undefined ? 1 : 0;
  const head = fields.slice(0, 3).map(key => choose(text[key], before[key]));
  head.push(ids.length ? 2 : before.attempts !== undefined ? 1 : 0);
  const want = head.concat(ids.flatMap(id => {
    const b = beforeCells.findIndex(([key]) => id === key);
    const t = last.get(id) ?? -1;
    return [b, t, ...cellFields.map(key => choose(text.attempts?.[id]?.[key], before.attempts?.[id]?.[key]))];
  }));
  const pack = call('merge', [bits(fields, key => before[key] !== undefined),
    beforeCells.map(([id]) => id), beforeCells.map(([, cell]) => bits(cellFields, key => cell[key] !== undefined)),
    mask, attempts.map(a => a.id), attempts.map(a => a.reply ?? ''), attempts.map(a => a.partialReply ?? '')], want);
  const record = {};
  fields.slice(0, 3).forEach((key, i) => {
    if (pack[i]) record[key] = pack[i] === 2 ? text[key] : before[key];
  });
  if (pack[3] === 1) record.attempts = before.attempts;
  if (pack[3] === 2) {
    record.attempts = {};
    for (let i = 4; i < pack.length; i += 4) {
      const [b, t, r, p] = pack.slice(i, i + 4);
      const id = b >= 0 ? beforeCells[b][0] : attempts[t].id;
      record.attempts[id] = {};
      [r, p].forEach((source, j) => {
        const key = cellFields[j];
        if (source) record.attempts[id][key] = source === 2 ? attempts[t][key] : beforeCells[b][1][key];
      });
    }
  }
  return record;
}
call('chars', [], [lair.TASK_PREVIEW_CHARS]);
for (const world of worlds) archive(world);
if (action === 'prepare') writeFileSync(join(work, 'cases.txt'), commands.join('\n') + '\n');
else {
  assert.equal(cursor, answers.length);
  console.log(worlds.length + ' worlds, ' + cursor + ' calls, ' + kd + ' KD-1, 0 unexplained');
}
