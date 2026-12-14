// generator.mjs
import assert from 'node:assert/strict';

export const NOW = 1700000000000;
export const MTIME = 1699999999000;
export const THREAD = 'abc';
export const FOLDER = '/work';

const KiB = 1024;
const MiB = 1024 * KiB;
const EDGE = 64 * KiB;
const LINE = MiB;
const WINDOW = 8 * MiB;
const REPLY = 32 * KiB;
const TOTAL = 2 * MiB;
const START = 1699999900000;
const END = 1699999950000;

const json = value => Buffer.from(JSON.stringify(value), 'utf8');
const bytes = value => Buffer.isBuffer(value) ? value : Buffer.from(value);
const range = (count, make) => Array.from({ length: count }, (_, i) => make(i));

function fixture(engine, suffix, input, meta = undefined) {
  return {
    name: `${engine}-${suffix}`,
    engine,
    input: bytes(input),
    meta: meta === undefined ? Buffer.alloc(0) : json(meta),
  };
}

function jsonl(lines, newline = true, separator = '\n') {
  const body = lines.map(line =>
    typeof line === 'string' ? line : JSON.stringify(line)
  ).join(separator);
  return Buffer.from(body + (newline && lines.length ? separator : ''), 'utf8');
}

function sizedLine(make, size) {
  const overhead = json(make('')).length;
  assert.ok(size >= overhead);
  const result = make('x'.repeat(size - overhead));
  assert.equal(json(result).length, size);
  return result;
}

// Fill an exact byte count with complete, individually readable JSONL lines.
function padding(size) {
  assert.ok(size >= 32);
  const count = Math.ceil(size / (512 * KiB));
  const parts = [];
  for (let i = 0; i < count; i++) {
    const length = Math.floor(size / (count - i));
    const row = sizedLine(value => ({ type: 'padding', value }), length - 1);
    parts.push(jsonl([row]));
    size -= length;
  }
  return Buffer.concat(parts);
}

function windowInput(first, last, target) {
  const head = jsonl(first);
  const tail = jsonl(last);
  const result = Buffer.concat([
    head,
    padding(target - head.length - tail.length),
    tail,
  ]);
  assert.equal(result.length, target);
  return result;
}

const text = text => ({ type: 'text', text });
const todoItems = [
  { content: '  Inspect input  ', status: 'completed' },
  { content: 'Write code', status: 'in_progress' },
  { content: 'Review', status: 'pending' },
  { content: 'Unknown status', status: 'paused' },
  { content: '   ', status: 'pending' },
  { content: 13 },
  null,
];

const manyTodos = range(34, i => ({
  content: i === 0 ? '界'.repeat(205) : `Task ${i}`,
  status: ['pending', 'in_progress', 'completed'][i % 3],
}));

const claudeUser = (content, extra = {}) => ({
  type: 'user',
  message: { content },
  ...extra,
});

const claudeAnswer = (content, model = 'claude-test', extra = {}) => ({
  type: 'assistant',
  message: { model, content },
  ...extra,
});

const toolUse = (id, name, input) => ({
  type: 'tool_use', id, name, input,
});

const toolResult = (id, extra = {}) => ({
  type: 'tool_result', tool_use_id: id, content: 'ok', ...extra,
});

function claudeCall(id, name, input, result = {}, timestamp = END) {
  return [
    claudeAnswer([toolUse(id, name, input)]),
    claudeUser([toolResult(id)], { timestamp, ...result }),
  ];
}

function* claudeCases() {
  const make = (suffix, lines, newline = true) =>
    fixture('claude', suffix, jsonl(lines, newline));

  yield make('rich', [
    { type: 'system', cwd: '/work/', entrypoint: 'lair-desktop' },
    claudeAnswer('Orphan answer'),
    claudeUser([text('  First\nrequest '), { type: 'image' }, text('第二段')], {
      timestamp: START,
    }),
    claudeAnswer([
      text('Opening'),
      { type: 'thinking', thinking: 'hidden' },
      toolUse('tool-1', 'Read', { file_path: 'example.txt' }),
      text('Closing'),
    ], 'claude-alpha', { timestamp: END }),
    claudeUser([toolResult('tool-1')]),
    claudeAnswer('More detail', 'claude-beta', {
      timestamp: '2023-11-14T22:13:19.000Z',
    }),
    claudeUser('Next request', { timestamp: '1699999999.125' }),
    claudeAnswer([text('Final reply')], 'claude-final', { timestamp: NOW }),
    { type: 'summary', summary: 'Summary title' },
    { type: 'ai-title', aiTitle: 'Automatic title' },
    { type: 'custom-title', customTitle: '  Chosen\n title  ' },
    { type: 'summary', summary: 'Later lower-ranked title' },
  ]);

  yield make('legacy', [
    claudeUser('Old string prompt'),
    claudeAnswer('Old string reply', undefined, { timestamp: 1699999999 }),
    { type: 'summary', title: 'Legacy summary' },
    { type: 'ai-title', title: 'Legacy automatic title' },
    { type: 'custom-title', customTitle: ' ', title: 'Legacy custom title' },
  ]);

  yield make('title-ranking', [
    claudeUser('Fallback prompt', { cwd: FOLDER, entrypoint: 'cli' }),
    { type: 'custom-title', customTitle: 'First custom' },
    { type: 'ai-title', aiTitle: 'Lower rank' },
    { type: 'custom-title', title: 'Last\tcustom' },
    { type: 'custom-title', customTitle: '  ' },
    { type: 'summary', summary: 'Ignored' },
  ]);

  yield make('head-only-title', [
    claudeUser('  Head  title \nwith whitespace  ', {
      cwd: FOLDER,
      entrypoint: 'legacy',
    }),
    claudeAnswer('Answer'),
  ]);

  // After trimming and title whitespace folding, the final emoji ends one
  // UTF-16 unit below, exactly at, or one unit beyond each limit.
  for (const [edge, delta] of [['under', -1], ['exact', 0], ['split', 1]]) {
    const customTitle = `  🧭\t  \n${'x'.repeat(120 - 5 + delta)}😀  `;
    const content = `  🧭${'界'.repeat(200 - 4 + delta)}😀  `;
    yield make(`utf16-${edge}`, [
      claudeUser('Plan work', { cwd: FOLDER }),
      { type: 'custom-title', customTitle },
      ...claudeCall('a', 'TodoWrite', { todos: [{ content, status: 'pending' }] }),
    ]);
  }

  yield make('filters', [
    claudeUser('Meta', { isMeta: true }),
    claudeUser('Sidechain', { isSidechain: true }),
    claudeUser('[Request interrupted by user]'),
    claudeUser([text(' [Request interrupted by user for tool use] ')]),
    claudeUser('<task-notification>\nevent\n</task-notification>', {
      origin: { kind: 'task-notification' },
    }),
    claudeUser('<task-notification>literal</task-notification>'),
    claudeUser('Prefix <task-notification>x</task-notification>', {
      origin: { kind: 'task-notification' },
    }),
    claudeUser('[Request interrupted by user] plus more'),
    claudeUser([text('Mixed result'), toolResult('missing')]),
    claudeAnswer('Hidden side reply', 'side', { isSidechain: true }),
    claudeAnswer('Synthetic placeholder', '<synthetic>'),
    claudeAnswer('API error retained', '<synthetic>', {
      isApiErrorMessage: true,
    }),
    claudeAnswer([null, text('Visible'), { type: 'tool_use' }], 'real-model'),
  ]);

  yield make('todo', [
    claudeUser('Plan work'),
    ...claudeCall('a', 'TodoWrite', { todos: todoItems }),
    claudeAnswer([toolUse('b', 'TodoWrite', { todos: [] })]),
    claudeUser([toolResult('b', { is_error: true })]),
    claudeAnswer([toolUse('c', 'TodoWrite', { todos: [] })]),
  ]);

  yield make('task-lifecycle', [
    claudeUser('Build a plan'),
    ...claudeCall('c1', 'TaskCreate', { subject: 'Initial' }, {
      toolUseResult: { task: { id: '1' } },
    }, START),
    ...claudeCall('c2', 'TaskCreate', {
      subject: ' ', description: 'Fallback description',
    }, { toolUseResult: { task: { id: '2' } } }, START + 1),
    ...claudeCall('c3', 'TaskCreate', { subject: 'Remove me' }, {
      toolUseResult: { task: { id: '3' } },
    }),
    ...claudeCall('u1', 'TaskUpdate', {
      taskId: '1', subject: 'Renamed', status: 'completed',
    }),
    ...claudeCall('u2', 'TaskUpdate', {
      taskId: '2', status: 'unknown',
    }),
    ...claudeCall('u3', 'TaskUpdate', {
      taskId: '3', status: 'deleted',
    }, {}, END + 1),
  ]);

  yield make('broken-task', [
    claudeUser('Broken update'),
    ...claudeCall('a', 'TaskCreate', { subject: 'Known task' }, {
      toolUseResult: { task: { id: '1' } },
    }),
    ...claudeCall('b', 'TaskUpdate', {
      taskId: 'missing', status: 'completed',
    }),
  ]);

  yield make('plan-recovery', [
    claudeUser('Recover plan'),
    ...claudeCall('a', 'TaskCreate', { subject: 'No returned id' }),
    ...claudeCall('b', 'TodoWrite', { todos: manyTodos }),
    claudeAnswer([toolUse('side', 'TodoWrite', { todos: [] })], 'side', {
      isSidechain: true,
    }),
    claudeUser([toolResult('side')]),
  ]);

  yield make('plan-clear', [
    claudeUser('Clear plan'),
    ...claudeCall('one', 'TodoWrite', { todos: todoItems }),
    ...claudeCall('two', 'TodoWrite', { todos: [] }),
  ]);

  yield make('plan-result-order', [
    claudeUser('Concurrent calls'),
    claudeAnswer([
      toolUse('first', 'TodoWrite', { todos: [{ content: 'First' }] }),
      toolUse('second', 'TodoWrite', { todos: [{ content: 'Second' }] }),
    ]),
    claudeUser([toolResult('second'), toolResult('first')], { timestamp: END }),
    claudeUser([toolResult('second')], { timestamp: NOW }),
  ]);

  yield make('wrong-folder', [
    claudeUser('Wrong folder', { cwd: '/other' }),
    claudeAnswer('Invisible'),
  ]);

  yield make('large-tool-result', [
    claudeUser('Keep this turn'),
    claudeUser([toolResult('t', { content: 'x'.repeat(LINE) })]),
    claudeAnswer('Still attached'),
  ]);

  yield make('large-meta', [
    claudeUser('Keep this turn'),
    { type: 'user', isMeta: true, message: { content: 'x'.repeat(LINE) } },
    { type: 'user', isSidechain: true, message: { content: 'x'.repeat(LINE) } },
    claudeAnswer('Still attached'),
  ]);

  yield make('unterminated-title', [
    claudeUser('Original prompt'),
    claudeAnswer('Complete reply'),
    { type: 'custom-title', customTitle: 'Tail only', timestamp: NOW },
  ], false);

  yield fixture('claude', 'title-outside-tail', Buffer.concat([
    jsonl([
      claudeUser('Head fallback', { cwd: FOLDER }),
      { type: 'custom-title', customTitle: 'Earlier custom title' },
    ]),
    padding(EDGE + 100),
    jsonl([{ type: 'summary', summary: 'Tail summary' }]),
  ]));
}

const grokUser = (content, extra = {}) => ({
  type: 'user', content, ...extra,
});

const grokAnswer = (content, extra = {}) => ({
  type: 'assistant', content, ...extra,
});

function grokSummary(extra = {}) {
  return {
    info: { id: THREAD, cwd: FOLDER },
    generated_title: '  Generated\n title  ',
    session_summary: 'Fallback summary',
    current_model_id: '  grok-test  ',
    updated_at: END,
    num_chat_messages: 7,
    ...extra,
  };
}

function* grokCases() {
  const make = (suffix, lines, options = {}) =>
    fixture('grok', suffix, jsonl(lines, options.newline ?? true),
      options.meta ?? grokSummary());

  yield make('rich', [
    grokAnswer('Orphan'),
    grokUser('<user_info>Environment</user_info>'),
    grokUser('Injected', { synthetic_reason: 'system' }),
    grokUser('  <user_query>\r\n  Original text  \r\n</user_query>  ', {
      timestamp: START,
      prompt_index: 0,
    }),
    grokAnswer([
      { text: 'First' }, null, { type: 'image' }, { text: 'Second' },
    ], { created_at: END, tool_calls: [{ id: '1' }, { id: '2' }] }),
    grokAnswer('', { timestamp: NOW, tool_calls: [{}] }),
    grokUser([{ text: 'Part A' }, { text: 'Part B' }], {
      synthetic_reason: null,
      created_at: '1699999999.25',
    }),
    grokAnswer('Done'),
  ]);

  yield make('legacy-summary', [
    grokUser('Legacy request', { created_at: 1699999900 }),
    grokAnswer('Legacy answer', { created_at: '2023-11-14T22:13:15Z' }),
  ], {
    meta: {
      info: { id: THREAD, cwd: '/work/' },
      session_summary: '  Legacy\t summary  ',
      updated_at: '1699999999',
      num_chat_messages: 2,
    },
  });

  yield make('query-wrappers', [
    grokUser('<user_info>Header with null index', { prompt_index: null }),
    grokUser('<user_info>Actual request', { prompt_index: 0 }),
    grokUser('<user_query></user_query>'),
    grokUser('<user_query>\n\nKeep extra lines\n\n</user_query>'),
    grokUser('Prefix <user_query>literal</user_query>'),
    grokUser('<user_query>unfinished'),
    grokUser('Excluded empty synthetic reason', { synthetic_reason: '' }),
    grokUser('Excluded boolean reason', { synthetic_reason: false }),
    grokAnswer('Last answer'),
  ]);

  yield make('metadata-fallback', [grokUser('Hello')], {
    meta: grokSummary({
      generated_title: '  ',
      session_summary: 'Fallback\nsummary',
      updated_at: 'invalid',
      num_chat_messages: -1,
      current_model_id: '  ',
    }),
  });

  yield make('minimal-summary', [grokUser('Hello')], {
    meta: { info: { id: THREAD, cwd: FOLDER } },
  });

  yield make('wrong-folder', [grokUser('Hello')], {
    meta: grokSummary({ info: { id: THREAD, cwd: '/other' } }),
  });

  yield make('wrong-summary-id', [grokUser('Hello')], {
    meta: grokSummary({ info: { id: 'different', cwd: FOLDER } }),
  });

  yield make('summary-over-limit', [grokUser('Hello')], {
    meta: grokSummary({ extra: 'x'.repeat(EDGE) }),
  });

  yield make('large-synthetic', [
    grokUser('Keep this turn'),
    { type: 'user', synthetic_reason: 'context', content: 'x'.repeat(LINE) },
    grokAnswer('Still attached'),
  ]);

  yield make('large-spaced-key', [
    grokUser('Keep this turn'),
    { 't ype': 'user', content: 'x'.repeat(LINE) },
    grokAnswer('Still attached'),
  ]);
  yield make('large-reordered', [
    grokUser('Keep this turn'),
    { timestamp: NOW, type: 'user', content: 'x'.repeat(LINE) },
    grokAnswer('After reordered oversized row'),
  ]);
}

const qwenUser = (value, extra = {}) => ({
  type: 'user',
  provenance: 'real_user',
  message: { parts: typeof value === 'string' ? [{ text: value }] : value },
  ...extra,
});

const qwenAnswer = (value, extra = {}) => ({
  type: 'assistant',
  message: { parts: typeof value === 'string' ? [{ text: value }] : value },
  ...extra,
});

const qwenTitle = (customTitle, extra = {}) => ({
  type: 'system',
  subtype: 'custom_title',
  systemPayload: { customTitle },
  ...extra,
});

const qwenTodo = todos => ({
  functionCall: { name: 'todo_write', args: { todos } },
});

function* qwenCases() {
  const make = (suffix, lines, newline = true) =>
    fixture('qwen', suffix, jsonl(lines, newline));

  yield make('rich', [
    qwenUser([
      { text: '  First request ' },
      { text: 'Hidden thought', thought: true },
      { inlineData: {} },
      { text: 'Second part' },
    ], { cwd: '/work/', timestamp: START, uuid: 'u' }),
    qwenAnswer([
      { text: 'Visible answer' },
      { text: 'Invisible answer', thought: true },
      { functionCall: { name: 'read_file', args: {} } },
      { functionCall: { name: 'hidden' }, thought: true },
      qwenTodo(todoItems),
      { text: 'More text', functionCall: { name: 'not-counted' } },
    ], { uuid: 'a', parentUuid: 'u', timestamp: END, model: 'qwen-test' }),
    { type: 'tool_result', uuid: 't', parentUuid: 'a' },
    qwenUser('Second request', {
      uuid: 'u2', parentUuid: 't', timestamp: '1699999999',
    }),
    qwenAnswer('Done', { uuid: 'a2', parentUuid: 'u2', model: 'qwen-final' }),
    qwenTitle('  Chosen\n title  ', { uuid: 'title', timestamp: NOW }),
  ]);

  yield make('legacy', [
    { type: 'user', message: { parts: [{ text: 'Old request' }] } },
    qwenAnswer('Old response', { model: 'legacy-model' }),
    qwenUser('Next'),
    qwenAnswer([{ text: 'Next response' }]),
  ]);

  yield make('provenance', [
    qwenUser('Injected', { provenance: 'synthetic' }),
    qwenUser('Null provenance', { provenance: null }),
    qwenUser([{ thought: true, text: 'Thought only' }]),
    qwenUser('Actual user'),
    qwenAnswer([{ text: 'Answer' }, null, { functionCall: {} }]),
  ]);

  yield make('no-human', [
    qwenUser('Injected', { provenance: 'system' }),
    qwenAnswer('No human', { model: 'orphan-model' }),
    qwenTitle('Title without user'),
  ]);

  yield make('branch', [
    qwenUser('Root', { uuid: 'root' }),
    qwenAnswer('Original', { uuid: 'a', parentUuid: 'root' }),
    qwenUser('Abandoned', { uuid: 'b', parentUuid: 'a' }),
    qwenAnswer([qwenTodo(todoItems)], {
      uuid: 'c', parentUuid: 'b', model: 'abandoned-model',
    }),
    qwenUser('Current', { uuid: 'd', parentUuid: 'a' }),
    qwenAnswer('Current answer', {
      uuid: 'e', parentUuid: 'd', model: 'current-model',
    }),
    qwenTitle('Independent title', { uuid: 'metadata', parentUuid: 'c' }),
  ]);

  yield make('cycle', [
    qwenUser('Cycle user', { uuid: 'u', parentUuid: 'a' }),
    qwenAnswer('Cycle answer', { uuid: 'a', parentUuid: 'u' }),
  ]);

  yield make('self-cycle', [
    qwenUser('Self', { uuid: 'u', parentUuid: 'u' }),
  ]);

  yield make('missing-parent', [
    qwenUser('Disconnected', { uuid: 'old' }),
    qwenUser('Available suffix', { uuid: 'u', parentUuid: 'missing' }),
    qwenAnswer('Reply', { uuid: 'a', parentUuid: 'u' }),
  ]);

  yield make('duplicate-uuid', [
    qwenUser('Earlier duplicate', { uuid: 'u', parentUuid: 'missing' }),
    qwenUser('Later duplicate', { uuid: 'u' }),
    qwenAnswer('Reply', { uuid: 'a', parentUuid: 'u' }),
  ]);

  yield make('mixed-uuid', [
    qwenUser('Unlinked old shape'),
    qwenAnswer('Unlinked answer'),
    qwenUser('Linked', { uuid: 'u' }),
    qwenAnswer('Linked answer', { uuid: 'a', parentUuid: 'u' }),
    qwenAnswer('Unlinked trailing answer'),
  ]);

  yield make('tool-leaf', [
    qwenUser('Root', { uuid: 'u' }),
    qwenAnswer('Chosen', { uuid: 'a', parentUuid: 'u' }),
    qwenUser('Other branch', { uuid: 'other', parentUuid: 'u' }),
    { type: 'tool_result', uuid: 'leaf', parentUuid: 'a' },
    qwenTitle('Last title', { uuid: 'title', parentUuid: 'other' }),
  ]);

  yield make('metadata-leaf', [
    qwenUser('No UUID'),
    qwenAnswer('No UUID'),
    qwenTitle('Metadata leaf', { uuid: 'meta', parentUuid: 'missing' }),
  ]);

  yield make('todo-order', [
    qwenUser('Plan'),
    qwenAnswer([qwenTodo(todoItems), qwenTodo(manyTodos)], {
      timestamp: START,
    }),
    qwenAnswer([
      { functionCall: { name: 'todo_write', args: { todos: 'invalid' } } },
      { functionCall: { name: 'other', args: { todos: [] } } },
    ], { timestamp: END }),
  ]);

  yield make('todo-clear', [
    qwenUser('Clear'),
    qwenAnswer([qwenTodo(todoItems)]),
    qwenAnswer([qwenTodo([])], { timestamp: END }),
  ]);

  yield make('thought-plan', [
    qwenUser('Thought plan'),
    qwenAnswer([{ ...qwenTodo(todoItems), thought: true }], {
      timestamp: END,
    }),
  ]);

  yield make('wrong-folder', [qwenUser('Wrong', { cwd: '/other' })]);

  yield make('large-legacy-user', [
    qwenUser('Old prompt'),
    { type: 'user', message: { parts: [{ text: 'x'.repeat(LINE) }] } },
    qwenAnswer('After legacy oversized row'),
  ]);

  yield make('large-before-chain', [
    qwenUser('x'.repeat(LINE)),
    qwenUser('Unrelated', { uuid: 'unrelated' }),
    qwenUser('Root', { uuid: 'root' }),
    qwenAnswer('Answer', { uuid: 'a', parentUuid: 'root' }),
  ]);

  yield make('large-adjacent-chain', [
    qwenUser('x'.repeat(LINE)),
    qwenUser('Root', { uuid: 'root' }),
    qwenAnswer('Answer', { uuid: 'a', parentUuid: 'root' }),
  ]);

  yield fixture('qwen', 'human-after-head', Buffer.concat([
    padding(EDGE + 1),
    jsonl([qwenUser('Late user'), qwenAnswer('Late reply')]),
  ]));

  yield make('unterminated-title', [
    qwenUser('Fallback'),
    qwenTitle('Complete title'),
    qwenTitle('Tail-only title', { timestamp: NOW }),
  ], false);
}

function* sharedFileCases(engine, user, answer, meta) {
  const make = (suffix, input) => fixture(engine, suffix, input, meta);
  const rows = (suffix, lines, newline = true) =>
    make(suffix, jsonl(lines, newline));

  yield make('empty', Buffer.alloc(0));

  yield rows('malformed', [
    '',
    '{bad json',
    'null',
    '[]',
    '42',
    '"string"',
    { type: 'unknown' },
    user('Valid prompt'),
    '{"type":"assistant",',
    answer('Valid reply'),
  ]);

  yield make('crlf', jsonl([
    user('Windows\r\nline endings', { timestamp: START }),
    answer('Answer\r\ncontinued'),
  ], true, '\r\n'));

  yield rows('missing-newline', [
    user('Complete prompt'),
    answer('Unterminated reply'),
  ], false);

  yield rows('single-no-newline', [user('Only unterminated row')], false);

  yield rows('utf8', [
    user('  café\t東京\n😀 e\u0301 \u00a0text  '),
    answer('中文 😀\nsecond line'),
    user('界'.repeat(130)),
    answer('é'.repeat(100)),
  ]);

  yield rows('utf8-clipping', [
    user('a'.repeat(REPLY - 2) + '😀tail'),
    answer('b'.repeat(REPLY - 1) + '界tail'),
    user('界'.repeat(11000)),
    answer('c'.repeat(REPLY - 3)),
    answer('😀'),
  ]);

  yield rows('reply-exact', [
    user('p'.repeat(REPLY)),
    answer('r'.repeat(REPLY)),
    answer('Extra after exact limit'),
  ]);

  yield rows('reply-separator', [
    user('Separator'),
    answer('a'.repeat(REPLY - 1)),
    answer('Second piece'),
  ]);

  yield rows('line-exact', [
    user('Before'),
    sizedLine(value => user(value), LINE),
    answer('Attached to exact-size user'),
  ]);

  yield rows('line-over', [
    user('Before'),
    sizedLine(value => user(value), LINE + 1),
    answer('Must not attach to previous user'),
    user('After'),
    answer('Recovered'),
  ]);

  yield rows('large-user', [
    user('Before'),
    user('x'.repeat(LINE + 300 * KiB)),
    answer('Dropped answer'),
    user('Next prompt'),
    answer('Next answer'),
  ]);

  yield rows('large-assistant', [
    user('Before'),
    answer('x'.repeat(LINE + 1)),
    answer('Small continuation'),
  ]);

  yield rows('turn-limit', range(203, i => [
    user(`Prompt ${i}`), answer(`Reply ${i}`),
  ]).flat());

  yield rows('total-limit', range(33, i => [
    user(`${i}:`.padEnd(REPLY, 'p')),
    answer(`${i}:`.padEnd(REPLY, 'r')),
  ]).flat());

  yield make('window-disjoint', windowInput(
    [user('Head only'), answer('Outside the retained window')],
    [user('Tail only'), answer('From the final region')],
    WINDOW + MiB,
  ));

  yield make('window-exact', windowInput(
    [user('First prompt'), answer('First reply')],
    [user('Last prompt'), answer('Last reply')],
    WINDOW,
  ));

  yield make('window-over', windowInput(
    [user('Cut first prompt'), answer('Orphan after cut')],
    [user('Last prompt'), answer('Last reply')],
    WINDOW + 1,
  ));

  const suffix = jsonl([user('At boundary'), answer('Kept reply')]);
  yield make('window-aligned', Buffer.concat([
    jsonl([user('Outside window')]),
    suffix,
    padding(WINDOW - suffix.length),
  ]));

  const unicodeRow = jsonl([user('😀'.repeat(100))]);
  const splitAt = unicodeRow.indexOf(Buffer.from('😀')) + 2;
  const finalRows = jsonl([user('After split'), answer('Safe UTF-8')]);
  yield make('window-utf8-split', Buffer.concat([
    unicodeRow,
    padding(WINDOW - (unicodeRow.length - splitAt) - finalRows.length),
    finalRows,
  ]));
}

const codexUser = text => ({ type: 'userMessage', text });
const agent = (text, phase = 'final_answer') => ({
  type: 'agentMessage', text, phase,
});
const plan = text => ({ type: 'plan', text });

function codexTurn(items, extra = {}) {
  return { items, startedAt: START, completedAt: END, ...extra };
}

function codexFixture(suffix, pages, threadOverrides = {}, listOverrides = {}) {
  const thread = {
    id: THREAD,
    cwd: FOLDER,
    name: '  Codex\n thread  ',
    model: { id: '  codex-model  ' },
    ...threadOverrides,
  };
  const list = {
    data: [{
      id: THREAD,
      cwd: FOLDER,
      name: thread.name,
      preview: 'Preview fallback',
      updatedAt: END,
      path: '/synthetic/rollout.jsonl',
      originator: 'lair-desktop',
    }],
    ...listOverrides,
  };
  return fixture('codex', suffix, json({ thread, pages, list }));
}

function codexPages(turns, width = 20) {
  const result = [];
  for (let offset = 0; offset < turns.length; offset += width) {
    const data = turns.slice(offset, offset + width);
    result.push({
      data,
      ...(offset + width < turns.length
        ? { nextCursor: `cursor-${result.length + 1}` }
        : {}),
    });
  }
  return result.length ? result : [{ data: [] }];
}

function* codexCases() {
  yield codexFixture('list-error', [{ data: [] }], {}, {
    rpcError: { code: -32601, message: 'Method not available' },
  });
  yield codexFixture('meta-error', [], { rpcError: { code: -32001, message: 'Gone' } });
  for (const [name, code, message] of [
    ['unsupported', -32601, 'Thread not found'],
    ['missing', -32602, 'Thread NOT FOUND'],
    ['rollout', -32001, 'No Rollout available'],
    ['unknown', -32001, '⚠️ Unknown Thread'],
    ['failed', -32001, 'Server busy'],
  ]) {
    yield codexFixture(name, [
      { data: [codexTurn([codexUser('Discard partial results')])], nextCursor: 'next' },
      { rpcError: { code, message } },
    ]);
  }

  yield codexFixture('rich', [
    {
      data: [
        codexTurn([
          codexUser('Recent request'),
          { type: 'reasoning', summary: 'Private reasoning' },
          agent('Intermediate', 'commentary'),
          { type: 'commandExecution' },
          { type: 'fileChange' },
          plan('- Initial plan'),
          plan('  - First step\r\n* Second step\n3. Third step\n\nPlain line'),
          agent('Recent answer'),
        ]),
        codexTurn([plan('- Earlier plan only')]),
      ],
      nextCursor: 'older',
    },
    {
      data: [
        codexTurn([
          { type: 'userMessage', content: [{ text: 'One' }, { text: 'Two' }] },
          codexUser('Additional prompt'),
          { type: 'agentMessage', content: [{ text: 'A' }, { text: 'B' }] },
          agent('Second answer'),
          { type: 'mcpToolCall' },
        ], { startedAt: 1699999800, completedAt: 1699999850 }),
      ],
    },
  ]);

  yield codexFixture('legacy', [{
    data: [
      {
        items: [
          { type: 'userMessage', content: [{ text: 'Legacy' }, null] },
          { type: 'agentMessage', content: [{ text: 'Old reply' }] },
        ],
      },
    ],
  }], { model: 'old-model', name: '  ' }, {
    data: [{
      id: THREAD,
      cwd: FOLDER,
      name: ' ',
      preview: '  Old\n preview  ',
      originator: 'external-cli',
      updatedAt: '1699999999.5',
    }],
  });

  yield codexFixture('empty', [{ data: [] }], {
    model: null, name: null,
  }, { data: [] });

  yield codexFixture('wrong-folder', [{ data: [] }], {
    cwd: '/other',
  }, { data: [] });

  yield codexFixture('trailing-slashes', [{
    data: [codexTurn([codexUser('Prompt'), agent('Reply')])],
  }], { cwd: '/work///' });

  yield codexFixture('item-shapes', [{
    data: [
      null,
      [],
      { items: null },
      codexTurn([
        null,
        1,
        {},
        { type: 'reasoning' },
        { type: 'userMessage', text: '', content: [{ text: 'Ignored' }] },
        { type: 'userMessage', content: [null, {}, { text: 'Prompt' }] },
        { type: 'agentMessage', text: ' ', phase: 'final_answer' },
        { type: 'agentMessage', content: [{ text: 'Visible' }] },
        { type: 'unknown' },
      ], { startedAt: 'invalid', completedAt: '1699999999.75' }),
      codexTurn([agent('Assistant only')]),
      codexTurn([codexUser('User only')]),
      codexTurn([{ type: 'commandExecution' }]),
    ],
  }], { model: 'x'.repeat(201), name: 'Title '.repeat(30) });

  yield codexFixture('plan-only', [{
    data: [
      codexTurn([plan('1. First\n- Second\n* Third')], {
        completedAt: null,
      }),
      codexTurn([codexUser('Older'), agent('Answer')]),
    ],
  }]);

  yield codexFixture('plan-limit', [{
    data: [
      codexTurn([
        codexUser('Plan'),
        plan(range(35, i =>
          `${i + 1}. ${i === 0 ? '界'.repeat(205) : `Step ${i}`}`
        ).join('\r\n')),
        plan('   '),
      ]),
    ],
  }]);

  yield codexFixture('plan-markers', [{
    data: [codexTurn([
      codexUser('Markers'),
      plan(' - spaced\n* item\n12. numbered\n-joined\n1.no-space\n• bullet\n\n  plain  '),
    ])],
  }]);

  yield codexFixture('empty-page', [
    { data: [], nextCursor: 'unused' },
    { data: [codexTurn([codexUser('Should not be requested')])] },
  ]);

  yield codexFixture('page-limit', range(41, i => ({
    data: [codexTurn([codexUser(`Page ${i}`)])],
    ...(i < 40 ? { nextCursor: `page-${i + 1}` } : {}),
  })));

  yield codexFixture('turn-limit', codexPages(range(203, i =>
    codexTurn([codexUser(`Prompt ${202 - i}`), agent(`Reply ${202 - i}`)])
  )));

  yield codexFixture('total-limit', codexPages(range(34, i =>
    codexTurn([
      codexUser(`${i}`.padEnd(REPLY, 'p')),
      agent('r'.repeat(REPLY)),
    ])
  )));

  yield codexFixture('oversized-prompt', [{
    data: [
      codexTurn([codexUser('x'.repeat(TOTAL + 1)), plan('- Still visible')]),
      codexTurn([codexUser('Older')]),
    ],
  }]);

  yield codexFixture('utf8-clipping', [{
    data: [codexTurn([
      codexUser('p'.repeat(REPLY - 1) + '😀'),
      agent('r'.repeat(REPLY - 2) + '界'),
      agent('Continuation'),
    ])],
  }], { model: { id: 'm'.repeat(200) } });

  yield codexFixture('list-metadata', [{ data: [] }], {
    model: {}, name: '',
  }, {
    data: [{
      id: THREAD,
      cwd: FOLDER,
      name: '',
      preview: 'Preview\t title '.repeat(20),
      originator: 'Lair',
      updatedAt: 'not-a-date',
      path: '',
    }],
  });
}

const openText = (value, extra = {}) => ({
  type: 'text', text: value, ...extra,
});

const openUser = (parts, info = {}) => ({
  info: { role: 'user', time: { created: START }, ...info },
  parts: typeof parts === 'string' ? [openText(parts)] : parts,
});

const openAnswer = (parts, info = {}) => ({
  info: {
    role: 'assistant',
    time: { created: START, completed: END },
    providerID: 'provider',
    modelID: 'model',
    ...info,
  },
  parts: typeof parts === 'string' ? [openText(parts)] : parts,
});

const openTodo = (todos, status = 'completed') => ({
  type: 'tool',
  tool: 'todowrite',
  state: { status, input: { todos } },
});

function openRow(extra = {}) {
  return {
    id: THREAD,
    directory: FOLDER,
    title: 'Database title',
    time_updated: MTIME,
    parent_id: null,
    time_archived: null,
    messages: 2,
    ...extra,
  };
}

function openFixture(suffix, messages, row = {}, info = { title: 'Export title' }) {
  return fixture('opencode', suffix, json({ info, messages }), openRow(row));
}

function* opencodeCases() {
  yield openFixture('numeric-string', [], { time_updated: '1699999999000' });
  yield openFixture('rich', [
    openAnswer('Orphan'),
    openUser([
      openText('  First part  '),
      openText('Synthetic', { synthetic: true }),
      openText('Ignored', { ignored: true }),
      { type: 'file' },
      openText('Second part'),
    ]),
    openAnswer([
      openText('First answer'),
      { type: 'reasoning', text: 'Hidden' },
      { type: 'tool', tool: 'read' },
      openTodo(todoItems),
      openText('Second answer', { synthetic: true }),
    ]),
    openAnswer('Summary', { summary: true, modelID: 'summary-model' }),
    openUser('Next request'),
    openAnswer('Final answer', {
      providerID: 'other',
      modelID: 'final',
      time: { completed: NOW },
    }),
  ], { messages: 6, directory: '/work/' }, {
    title: '  Exported\n title  ',
  });

  yield openFixture('legacy', [
    { info: { role: 'user' }, parts: [openText('Legacy prompt')] },
    { info: { role: 'assistant' }, parts: [openText('Legacy answer')] },
  ], { time_updated: 0 }, {});

  yield openFixture('default-titles', [
    openUser('Prompt'), openAnswer('Answer'),
  ], { title: 'New session - 2023-11-14' }, {
    title: 'Child session - 2023-11-14',
  });

  yield openFixture('database-fallback', [
    openUser('Prompt'), openAnswer('Answer'),
  ], { title: '  Database\n fallback  ' }, {
    title: 'New session - generated',
  });

  yield openFixture('compaction', [
    openUser('Original'),
    openAnswer('Original reply'),
    openUser([openText('Synthetic user', { synthetic: true })]),
    openAnswer('Do not attach', { modelID: 'after-compaction' }),
    openUser([{ type: 'file' }]),
    openAnswer([openTodo(todoItems)], { modelID: 'plan-model' }),
    openUser('Next real request'),
    openAnswer('Recovered', { providerID: '', modelID: 'missing-provider' }),
  ], { messages: 8 });

  yield openFixture('plan-order', [
    openUser('Plan'),
    openAnswer([openTodo(todoItems), openTodo(manyTodos)], {
      time: { created: START },
    }),
    openAnswer([
      openTodo([], 'error'),
      openTodo('malformed'),
      { type: 'text', tool: 'todowrite', text: 'Not a tool' },
    ]),
  ], { messages: 3 });

  yield openFixture('plan-clear', [
    openUser('Clear'),
    openAnswer([openTodo(todoItems), openTodo([])]),
  ]);

  yield openFixture('plan-error', [
    openUser('Plan'),
    openAnswer([openTodo(todoItems)]),
    openAnswer([openTodo([], 'error')]),
  ], { messages: 3 });

  yield openFixture('summary-only', [
    openUser('Prompt'),
    openAnswer([openText('Summary'), openTodo(todoItems)], { summary: true }),
  ]);

  yield openFixture('archived', [], { time_archived: END });
  yield openFixture('child', [], { parent_id: 'parent' });
  yield openFixture('no-messages', [], { messages: 0 });
  yield openFixture('wrong-folder', [], { directory: '/other' });
  yield openFixture('multiple-slashes', [], { directory: '/work///' });
  yield openFixture('open-boundary', [], { time_updated: NOW - 120000 });
  yield openFixture('open-inside', [], { time_updated: NOW - 119999 });
  yield openFixture('future-time', [], { time_updated: NOW + 1000 });
  yield openFixture('empty-export', [], { messages: 1 });
  yield openFixture('bad-messages', {}, { messages: 1 });
  yield openFixture('bad-message', [openUser('Prompt'), null]);
  yield openFixture('bad-parts', [{ info: { role: 'user' }, parts: null }]);
  yield openFixture('bad-info', [{ parts: [] }]);

  yield fixture('opencode', 'invalid-json', '{"messages":[', openRow());
  yield fixture('opencode', 'invalid-root', json([]), openRow());

  yield openFixture('utf8-clipping', [
    openUser('p'.repeat(REPLY - 1) + '😀'),
    openAnswer('r'.repeat(REPLY - 2) + '界'),
  ]);

  yield openFixture('turn-limit', range(202, i => [
    openUser(`Prompt ${i}`), openAnswer(`Reply ${i}`),
  ]).flat(), { messages: 404 });

  yield openFixture('total-limit', range(33, i => [
    openUser(`${i}`.padEnd(REPLY, 'p')),
    openAnswer('r'.repeat(REPLY)),
  ]).flat(), { messages: 66 });

  // About 21 MiB of real content (JSON32): a 12 MiB prompt, a 9 MiB reply and 20000 tool parts.
  yield openFixture('export-content', [
    openUser('p'.repeat(12 * MiB) + '😀'),
    openAnswer([
      openText('界'.repeat(3 * MiB)),
      ...range(20000, () => ({ type: 'tool', tool: 'read' })),
    ]),
  ]);

  // Trailing JSON whitespace keeps the export valid at either size.
  for (const [suffix, size] of [
    ['export-exact', 32 * MiB],
    ['export-over', 32 * MiB + 1],
  ]) {
    const prefix = json({
      info: { title: 'Export title' },
      messages: [openUser('Prompt'), openAnswer('Reply')],
    });
    const input = Buffer.alloc(size, 0x20);
    prefix.copy(input);
    yield fixture('opencode', suffix, input, openRow());
  }
}

function external(engine, thread, forks = []) {
  return {
    engine,
    thread,
    forks,
    source: 'synthetic',
    mode: 'fork',
    importedAt: new Date(START).toISOString(),
  };
}

function* boundCases() {
  const make = (suffix, sessions) => fixture('bound', suffix, json(sessions));

  yield make('empty', []);

  yield make('paths', [
    {
      id: 'original',
      externalThread: external('claude', 'abc', ['fork-1', 'fork-2']),
      engine: 'grok',
      terminal: { cliSession: 'terminal' },
      engineThreads: {
        codex: { threadId: 'slot' },
        'qwen:account:primary': { threadId: 'qwen-thread' },
        'opencode:local': { threadId: 'open-thread' },
      },
    },
    { id: 'default-cli', terminal: { cliSession: 'abc' } },
    { id: 'unbound' },
  ]);

  yield make('first-wins', [
    {
      id: 'first',
      externalThread: external('codex', 'abc', ['fork', 'abc', 'fork']),
      terminal: { cliSession: 'abc' },
      engineThreads: { 'codex:one': { threadId: 'fork' } },
    },
    {
      id: 'second',
      externalThread: external('codex', 'fork', ['abc', 'new']),
      engineThreads: {
        'codex:two': { threadId: 'abc' },
        claude: { threadId: 'abc' },
      },
    },
  ]);

  yield make('temporary', [
    {
      id: 'temp-host',
      externalThread: external('claude', 'abc', ['fork']),
      terminal: { cliSession: 'ignored-cli' },
    },
    {
      id: 'flagged',
      temporary: true,
      engineThreads: { codex: { threadId: 'ignored-slot' } },
    },
    {
      id: 'temp-both',
      temporary: true,
      externalThread: external('grok', 'ignored'),
    },
    {
      id: 'kept',
      temporary: false,
      externalThread: external('claude', 'abc', ['fork']),
    },
  ]);

  yield make('slots', [
    {
      id: 'slots',
      engineThreads: {
        codex: { threadId: 'abc' },
        'codex:account': { threadId: 'def' },
        'codex:account:extra': { threadId: 'ghi' },
        'claude:': { threadId: 'abc' },
        'grok:one': { threadId: '' },
        qwen: {},
        opencode: null,
      },
    },
    { id: 'empty-cli', terminal: { cliSession: '' } },
    { id: 'explicit-cli', engine: 'qwen', terminal: { cliSession: 'abc' } },
  ]);

  yield make('old-shapes', [
    {
      id: 'legacy',
      externalThread: { engine: 'grok', thread: 'abc' },
      terminal: { cliSession: 'old' },
    },
    { id: 'empty', engineThreads: {}, terminal: {} },
    {
      id: 'later',
      engineThreads: {
        'grok:legacy': { threadId: 'abc' },
        'claude:legacy': { threadId: 'abc' },
      },
    },
  ]);
}

export function* generateCases() {
  yield* claudeCases();
  yield* sharedFileCases('claude', claudeUser, claudeAnswer);

  yield* grokCases();
  yield* sharedFileCases('grok', grokUser, grokAnswer, grokSummary());

  yield* qwenCases();
  yield* sharedFileCases('qwen', qwenUser, qwenAnswer);

  yield* codexCases();
  yield* opencodeCases();
  yield* boundCases();
  yield* policyCases();
  yield* activityCases();
  yield* directoryCases();
}

// File names are synthetic and confined to one newly created fixture home.
function* policyCases() {
  const names = [
    'announcement_state.json', 'auth.json', 'chat_history.jsonl', 'events.jsonl',
    'notes.lock', 'prompt_context.json', 'resources_state.json', 'rewind_points.jsonl',
    'signals.json', 'summary.json', 'system_prompt.txt', 'title_refresh_idx',
    'tool_definitions.json', 'updates.jsonl', 'usage.json',
  ];
  const env = {
    QWEN_HOME: ' /data/qwen ', QWEN_RUNTIME_DIR: ' /run/qwen ',
    CLAUDE_CODE_PROJECT_DIR_NAME: ' fixed ', XDG_DATA_HOME: '/data',
  };
  const cases = [
    ['default', {}],
    ['overrides', { env, folder: '/folder Name/한글😀/' }],
    ['relative', { env: { XDG_DATA_HOME: 'local', QWEN_HOME: ' ' }, folder: '/a///' }],
    ['directory', { directory: 'summary.json' }],
    ['existing', { exists: true }],
    ['rollback', { canLoad: false }],
    ['load-error', { rejectLoad: true }],
    ['inside-source', { targetRoot: 'origin/copy' }],
    ['sibling', { targetRoot: 'origin-copy' }],
    ['no-capability', { canLoad: null }],
    ['invalid', { thread: '.hidden' }],
    ['empty', { names: [] }],
    ['all-skipped', { names: ['auth.json', 'other.lock'] }],
    ['long-id', { thread: 'a'.repeat(129) }],
  ];
  for (const [suffix, changes] of cases) {
    yield fixture('policy', suffix, json({
      names, folder: FOLDER, env: {}, thread: THREAD, canLoad: true, sourceRoot: "origin", targetRoot: "destination", ...changes,
    }));
  }
}

function* activityCases() {
  for (const [suffix, active] of [
    ['active-text', ['abc']], ['active-id', [{id:'abc'}]],
    ['active-camel', [{sessionId:'abc'}]], ['active-legacy', [{session_id:'abc'}]],
    ['active-precedence', [{id:'other',sessionId:'abc'}]], ['active-large',['abc','x'.repeat(65536)]],
  ]) {
    yield {...fixture('grok',suffix,jsonl([grokUser('Active')]),grokSummary()), active};
  }
  for (const [suffix, active] of [
    ['active', {pid:73,sessionId:'abc'}], ['active-other',{pid:73,sessionId:'else'}],
    ['active-invalid',{pid:0,sessionId:'abc'}], ['active-no-pid',{sessionId:'abc'}],
    ['active-large',{sessionId:'abc',pid:73,padding:'x'.repeat(16384)}],
  ]) {
    yield {...fixture('claude',suffix,jsonl([claudeUser('Active')])), active};
  }
}

function* directoryCases() {
  for (const [engine, base, user] of [
    ['claude', '/home/projects/-work', claudeUser],
    ['qwen', '/home/projects/-work/chats', qwenUser],
    ['grok', '/home/sessions/%2Fwork', null],
  ]) {
    const entries = range(110, i => {
      const id = 'id' + i;
      const mtime = NOW - (110 - i) * 3000;
      const cwd = i >= 106 ? '/different' : FOLDER;
      const content = engine === 'grok'
        ? JSON.stringify(grokSummary({ info: { id, cwd }, updated_at: NOW - i * 5000 }))
        : jsonl(engine === 'qwen' && i >= 55 ? [] : [user('Request ' + i, { cwd })]).toString();
      return { name: engine === 'grok' ? id : id + '.jsonl', mtime, content };
    });
    entries.push({ name: '.bad.jsonl', mtime: NOW, content: '' });
    if (engine !== 'grok') entries.push({ name: 'extra.log', mtime: NOW, content: '' });
    yield fixture('directory', engine, json({ engine, base, entries }));
  }
}
