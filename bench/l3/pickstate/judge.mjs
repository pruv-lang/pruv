import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [copy, seed = '1', random = '600'] = process.argv.slice(2);
const pinned = {
  "dedup": [
    [
      211,
      [
        "      for (const thread of view.threads) {",
        "        const key = threadKey(thread.source, thread.thread);",
        "        if (!seen.has(key)) { seen.add(key); entry.threads.push(thread); }",
        "      }"
      ]
    ]
  ],
  "migrate": [
    [
      16,
      [
        "const picked = new Map<string, Set<string> | null>();",
        "export const threadKey = (source: string, thread: string): string => `${source}\\n${thread}`;"
      ]
    ],
    [
      29,
      [
        "let host: ThreadsHost | null = null;"
      ]
    ],
    [
      50,
      [
        "const entries = new Map<string, Entry>();"
      ]
    ],
    [
      56,
      [
        "const defaultKeyOf = (entry: Entry): string => {",
        "  const first = entry.threads.find(thread => !thread.boundSessionId);",
        "  return first ? threadKey(first.source, first.thread) : '';",
        "};",
        "",
        "export const isRowPicked = (rowId: string): boolean => picked.has(rowId);",
        "",
        "export function setRowPicked(rowId: string, on: boolean): void {",
        "  overCache = undefined;",
        "  if (on) { if (!picked.has(rowId)) picked.set(rowId, null); } else picked.delete(rowId);",
        "}"
      ]
    ],
    [
      69,
      [
        "export function prunePicked(keep: (rowId: string) => boolean): boolean {",
        "  let changed = false;",
        "  for (const rowId of [...picked.keys()]) if (!keep(rowId)) { picked.delete(rowId); changed = true; }",
        "  if (changed) overCache = undefined;",
        "  return changed;",
        "}"
      ]
    ],
    [
      78,
      [
        "let overCache: PickOver | undefined;",
        "export function pickedOver(): PickOver {",
        "  if (overCache !== undefined) return overCache;",
        "  let over: PickOver = picked.size > MIGRATE_RUN_LIMITS.rows ? 'folders' : '';",
        "  if (!over) for (const state of picked.values()) if (state !== null && state.size > MIGRATE_RUN_LIMITS.threadsPerRow) { over = 'chats'; break; }",
        "  overCache = over;",
        "  return over;",
        "}",
        "",
        "export function pickedCounts(): { folders: number; threads: number } {",
        "  let threads = 0;",
        "  for (const state of picked.values()) threads += state === null ? 1 : state.size;",
        "  return { folders: picked.size, threads };",
        "}"
      ]
    ],
    [
      94,
      [
        "export function pickedRows(): MigrateWorkRow[] {",
        "  const rows: MigrateWorkRow[] = [];",
        "  for (const [rowId, state] of picked) {",
        "    if (state === null) { rows.push({ rowId }); continue; }",
        "    rows.push({ rowId, threads: [...state].map(key => { const cut = key.indexOf('\\n'); return { source: key.slice(0, cut), thread: key.slice(cut + 1) }; }) });",
        "  }",
        "  return rows;",
        "}",
        "",
        "export function clearPicked(): void { overCache = undefined; picked.clear(); }",
        "",
        "function isChecked(entry: Entry, thread: MigrateThreadRow): boolean {",
        "  const state = picked.get(entry.rowId);",
        "  if (state === undefined || thread.boundSessionId) return false;",
        "  const key = threadKey(thread.source, thread.thread);",
        "  return state === null ? key === defaultKeyOf(entry) : state.has(key);",
        "}"
      ]
    ],
    [
      113,
      [
        "export function pickThread(rowId: string, index: number, on: boolean): void {",
        "  const entry = entries.get(rowId);",
        "  const thread = entry?.threads[index];",
        "  if (!entry || !thread || thread.boundSessionId) return;",
        "  const key = threadKey(thread.source, thread.thread);",
        "  const current = picked.get(rowId);",
        "  const next = new Set<string>();",
        "  if (current === null) { const shown = defaultKeyOf(entry); if (shown) next.add(shown); }",
        "  else if (current) for (const item of current) next.add(item);",
        "  if (on) next.add(key); else next.delete(key);",
        "  overCache = undefined;",
        "  picked.set(rowId, next);",
        "}"
      ]
    ],
    [
      128,
      [
        "export function syncThreadChecks(): void {",
        "  for (const entry of entries.values()) {",
        "    const folderOk = host?.selectable(entry.rowId) ?? false;",
        "    for (const check of entry.checks) {",
        "      const checked = isChecked(entry, check.thread);",
        "      const disabled = !folderOk || !!check.thread.boundSessionId;",
        "      if (check.input.checked !== checked) check.input.checked = checked;",
        "      if (check.input.disabled !== disabled) check.input.disabled = disabled;",
        "    }",
        "  }",
        "}"
      ]
    ]
  ],
  "question": [
    [
      10,
      [
        "export const RECOMMENDED_TAIL = /\\s*\\((?:recommended|추천|권장|권고)\\)\\s*$/i;"
      ]
    ],
    [
      13,
      [
        "const picks = new Map<string, QuestionPick[]>();"
      ]
    ],
    [
      19,
      [
        "export function picksOf(approval: Approval): QuestionPick[] {",
        "  const found = picks.get(approval.id);",
        "  if (found) return found;",
        "  const made = (approval.questions ?? []).map((): QuestionPick => ({ picked: [], other: '', otherOn: false, mockup: false }));",
        "  picks.set(approval.id, made);",
        "  return made;",
        "}",
        "",
        "export function dropPicks(approvalId: string): void { picks.delete(approvalId); }"
      ]
    ],
    [
      30,
      [
        "export function answerOf(question: ApprovalQuestion, pick: QuestionPick): string {",
        "  const other = pick.otherOn ? pick.other.trim() : '';",
        "  if (!question.multiSelect) return other || pick.picked[0] || '';",
        "  return [...question.options.map(option => option.label).filter(label => pick.picked.includes(label)), ...(other ? [other] : [])].join(', ');",
        "}",
        "",
        "/** 보낼 답(질문 전문 → 답). 하나라도 비었으면 null. */",
        "export function answersOf(approval: Approval): Record<string, string> | null {",
        "  const questions = approval.questions ?? [];",
        "  const chosen = picksOf(approval);",
        "  const entries = questions.map((question, index) => [question.question, answerOf(question, chosen[index])] as const);",
        "  return entries.length && entries.every(([, answer]) => answer) ? Object.fromEntries(entries) : null;",
        "}",
        "",
        "const same = (left: string, right: string): boolean => left.trim().toLowerCase() === right.trim().toLowerCase();"
      ]
    ],
    [
      50,
      [
        "export function findOption(approval: Approval, label: string, header?: string): { question: number; label: string } | null {",
        "  const found: { question: number; label: string }[] = [];",
        "  (approval.questions ?? []).forEach((question, index) => {",
        "    if (header !== undefined && !same(question.header, header)) return;",
        "    const option = question.options.find(item => same(item.label, label));",
        "    if (option) found.push({ question: index, label: option.label });",
        "  });",
        "  return found.length === 1 ? found[0] : null;",
        "}"
      ]
    ],
    [
      81,
      [
        "export function choose(approval: Approval, found: { question: number; label: string }, from: 'mockup' | 'band', toggle: boolean): void {",
        "  const question = (approval.questions ?? [])[found.question];",
        "  const pick = picksOf(approval)[found.question];",
        "  if (!question || !pick) return;",
        "  if (question.multiSelect) pick.picked = pick.picked.includes(found.label) ? (toggle ? pick.picked.filter(label => label !== found.label) : pick.picked) : [...pick.picked, found.label];",
        "  else { pick.picked = [found.label]; pick.otherOn = false; }",
        "  pick.mockup = from === 'mockup';",
        "  changed(approval.id);",
        "}"
      ]
    ]
  ],
  "limits": [
    [
      320,
      [
        "export const MIGRATE_RUN_LIMITS = {",
        "  rows: 200, threadsPerRow: 100, rulesKeys: 60,",
        "  /** 기억 옮기기(M10): 한 번에 저장하는 항목 수, 붙여넣기 글 상한(글자 수), 한 번에 내는 후보 수(나누기·목록이 같이 쓴다) */",
        "  memoryItems: 60, memoryPaste: 256 * 1024, memoryCandidates: 200,",
        "} as const;",
        "",
        "/** 옮길 폴더 하나. threads 를 안 주면 가장 최근 대화 하나, 빈 배열이면 프로젝트 등록만 한다 */"
      ]
    ]
  ]
};
function excerpt(file, blocks) {
  const lines = readFileSync(join(copy, 'src', file), 'utf8').split('\n');
  return blocks.map(([start, expected]) => {
    const actual = lines.slice(start - 1, start - 1 + expected.length);
    expected.forEach((line, i) => assert.equal(actual[i], line, file + ':' + (start + i)));
    return actual.join('\n');
  }).join('\n');
}
const migrate = excerpt('renderer/migrate-threads.ts', pinned.migrate);
const question = excerpt('renderer/question-picks.ts', pinned.question);
const limits = excerpt('shared/requests/migrate.ts', pinned.limits);
const dedupCode = excerpt('renderer/migrate-threads.ts', pinned.dedup);
const compile = (ts, result) => new Function(stripTypeScriptTypes(ts.replace(/^export /gm, '')) + '\nreturn ' + result)();
const m = compile(limits + '\n' + migrate,
  '({entries, defaultKeyOf, threadKey, setRowPicked, prunePicked, pickedOver, pickedCounts, pickedRows, clearPicked, isChecked, pickThread, syncThreadChecks, setHost: next => { host = next; }})');
const q = compile('const changed = () => {};\n' + question,
  '({RECOMMENDED_TAIL, picksOf, dropPicks, answerOf, answersOf, same, findOption, choose})');
const dedup = compile('const threadKey = ' + m.threadKey.toString() + ';\n' +
  'function dedup(threads) { const seen = new Set(); const entry = {threads: []}; const view = {threads};\n' +
  dedupCode + '\nreturn entry.threads; }', 'dedup');

const cases = [];
const hex = s => Buffer.from(s).toString('hex') || '-';
const list = (v, f = Number) => [v.length, ...v.map(f)];
const emit = (input, expected, kd = false) => cases.push({input: input.join(' '), expected: expected.join(' '), kd});
let state = Number(seed) >>> 0;
function rand(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return Math.floor(state / 2 ** 32 * n);
}
const coin = () => rand(2) === 1;

let rows;
function init(sizes, loaded, bound) {
  m.clearPicked();
  m.entries.clear();
  rows = sizes.map((n, r) => {
    const threads = Array.from({length: n}, (_, i) => ({
      source: 's' + (i % 2), thread: String(i), boundSessionId: bound(r, i)
    }));
    const entry = { rowId: String(r), threads, checks: [] };
    if (loaded[r]) m.entries.set(entry.rowId, entry);
    return entry;
  });
  const start = [0];
  sizes.forEach(n => start.push(start.at(-1) + n));
  emit(['init', ...list(start), ...list(loaded), ...list(rows.flatMap(r => r.threads), t => +Boolean(t.boundSessionId))], ['init']);
}

function step(kind, ...args) {
  let changed = false;
  if (kind === 'row') m.setRowPicked(String(args[0]), Boolean(args[1]));
  if (kind === 'thread') m.pickThread(String(args[0]), args[1], Boolean(args[2]));
  if (kind === 'prune') changed = m.prunePicked(r => args[Number(r)+1] === 1);
  if (kind === 'clear') m.clearPicked();
  const flat = m.pickedRows().flatMap(({rowId, threads}) => threads === undefined
    ? [Number(rowId), -1]
    : [Number(rowId), threads.length, ...threads.map(t => Number(t.thread))]);
  const { folders, threads } = m.pickedCounts();
  const checks = rows.flatMap(r => [
    r.threads.findIndex(t => m.threadKey(t.source, t.thread) === m.defaultKeyOf(r)),
    ...r.threads.map(t => +m.isChecked(r, t))
  ]);
  emit([kind, ...args], [+changed, folders, threads, ['', 'folders', 'chats'].indexOf(m.pickedOver()), ...list(flat), ...checks]);
}

init([102, ...Array(200).fill(0)], Array(201).fill(true), () => '');
for (let i = 0; i <= 100; ++i) step('thread', 0, i, 1);
for (let i = 1; i <= 200; ++i) step('row', i, 1);
step('row', 2, 0);
step('thread', 0, 5, 0);
step('thread', 0, 5, 1);
step('clear');
for (let seq = 0; seq < 12; ++seq) {
  init([0, 1, 4, 4, 5, 3], [1, 1, 1, 1, 0, 1], (r, i) => r === 1 || (i === 0 && coin()) ? 'bound' : '');
  step('row', 1, 1);
  step('thread', 1, 0, 0);
  step('thread', 4, 0, 1);
  for (let i = seq; i < Number(random); i += 12) {
    const r = rand(rows.length);
    const op = rand(12);
    if (op < 4) step('row', r, +coin());
    else if (op < 10) step('thread', r, rand(rows[r].threads.length + 2) - 1, +coin());
    else if (op === 10) step('prune', ...list(rows.map(coin)));
    else step('clear');
  }
}
for (const folderOk of [false, true]) for (const bound of ['', 'bound']) {
  const checks = [{input: {}, thread: {source: 's', thread: 't', boundSessionId: bound}}];
  m.clearPicked();
  m.entries.clear();
  m.entries.set('0', {rowId: '0', checks, threads: checks.map(x => x.thread)});
  m.setHost({selectable: () => folderOk});
  m.syncThreadChecks();
  emit(['disabled', +folderOk, +Boolean(bound)], [+checks[0].input.disabled]);
}

function dedupCase(sources, threads) {
  const items = threads.map((thread, i) => ({source: sources[i], thread, i}));
  emit(['dedup', ...list(sources, hex), ...list(threads, hex)], dedup(items).map(t => t.i));
}
dedupCase([], []);
dedupCase(['a','b','a','b','a'], ['x','x','x','y','y']);
const white = [...'\t\n\v\f\r \xa0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200a\u2028\u2029\u202f\u205f\u3000\ufeff'];
for (const ws of [...white, '\x85', '\u200b']) {
  for (const suffix of ['(ReCoMmEnDeD)', '(추천)', '(권장)', '(권고)', '(recommendKd)', '(추천) x']) {
    const label = '한😺' + ws + suffix + ws;
    emit(['shown', hex(label)], [Buffer.byteLength(label.replace(q.RECOMMENDED_TAIL, ''))]);
  }
  emit(['same', hex(ws + 'A' + ws), hex('a')], [+q.same(ws + 'A' + ws, 'a')]);
}
const asciiSame = (a,b) => a.trim().replace(/[A-Z]/g, c => c.toLowerCase()) === b.trim().replace(/[A-Z]/g, c => c.toLowerCase());
for (const [a,b] of [['K','k'], ['É','é'], ['Σ','σ'], ['İ','i\u0307'], ['', ''], ['x','y']]) {
  const ts = q.same(a,b);
  const spec = asciiSame(a,b);
  const kd = spec !== ts;
  emit(['same', hex(a), hex(b)], [+(kd ? spec : ts)], kd);
}
const pool = ['', 'A', 'a', 'B', '한', '😺', ' É ', ' x ', '\u200b', '권장'];
const sample = a => a[rand(a.length)];
function questions(options, multi, selected, other, otherOn, headers, label, header, choice) {
  const start = [0];
  options.forEach(a => start.push(start.at(-1) + a.length));
  const approval = {id: 'test', questions: options.map((a,i) => ({
    options: a.map(label => ({label})), header: headers[i], question: String(i), multiSelect: multi[i]
  }))};
  const picks = q.picksOf(approval);
  const mock = options.map(coin);
  picks.forEach((p,i) => Object.assign(p, {picked: [...new Set(selected[i])], other: other[i], otherOn: otherOn[i], mockup: mock[i]}));
  const flags = () => options.flatMap((a,i) => a.map(x => +picks[i].picked.includes(x)));
  const data = [...list(options.flat(), hex), ...list(start), ...list(multi), ...list(other,hex),
    ...list(otherOn), ...list(flags()), ...list(mock)];
  const found = q.findOption(approval,label,header);
  const matches = approval.questions.flatMap((question, i) => {
    if (header !== undefined && !asciiSame(question.header, header)) return [];
    const index = question.options.findIndex(o => asciiSame(o.label, label));
    return index < 0 ? [] : [[i, index]];
  });
  const [fq, fo] = matches.length === 1 ? matches[0] : [-1, -1];
  const tsQ = found?.question ?? -1;
  const tsO = found ? options[found.question].indexOf(found.label) : -1;
  const kd = fq !== tsQ || fo !== tsO;
  emit(['question', ...data, ...list(headers,hex), hex(label), +(header !== undefined), hex(header ?? '')],
    [+Boolean(q.answersOf(approval)), kd ? fq : tsQ, kd ? fo : tsO, ...approval.questions.map((x,i) => hex(q.answerOf(x,picks[i])))], kd);
  const [row, index, from, toggle] = choice;
  const target = options[row]?.[index];
  if (target !== undefined) q.choose(approval, {question: row, label: target}, from ? 'mockup' : 'band', toggle);
  emit(['choose', ...data, row, index, +from, +toggle],
    [...flags(), ...picks.map(p => +p.otherOn), ...picks.map(p => +p.mockup)]);
  q.dropPicks(approval.id);
}
questions([], [], [], [], [], [], '', undefined, [-1, -1, false, false]);
questions([['K']], [false], [['K']], [''], [false], ['H'], 'k', undefined, [0,0,true,false]);
questions([['A']], [false], [[]], [''], [false], ['É'], 'a', 'é', [0,0,false,false]);
questions([['',''], ['A','a','A']], [true,false], [[''],['A']], ['',''], [false,true],
  ['x','Y'], 'a', ' y ', [0,0,true,true]);
for (let k = 0; k < Number(random); ++k) {
  const options = Array.from({length: rand(6)}, () => Array.from({length: rand(7)}, () => sample(pool)));
  const multi = options.map(coin);
  const selected = options.map((a,i) => multi[i] ? a.filter(coin) : a.length && coin() ? [sample(a)] : []);
  const headers = options.map(() => sample(pool));
  const r = rand(options.length+2)-1;
  questions(options, multi, selected, options.map(() => sample(white) + sample(pool) + sample(white)),
    options.map(coin), headers, sample(pool), coin() ? sample(pool) : undefined,
    [r, rand((options[r]?.length ?? 0)+2)-1, coin(), coin()]);
  const n = rand(20);
  dedupCase(Array.from({length:n}, () => sample(pool)), Array.from({length:n}, () => sample(pool)));
}
console.log(JSON.stringify(cases));
