import fs from 'node:fs';
import path from 'node:path';
import assert from 'node:assert/strict';
import { stripTypeScriptTypes } from 'node:module';

const [dir, seedText = '1', randomText = '500'] = process.argv.slice(2);
const pinned = fs.readFileSync(path.join(dir, 'src/backend/claude-worker.ts'), 'utf8').split(/\r?\n/);
const exact = [
  [19, "type RecordValue = Record<string, unknown>;"],
  [25, "function object(value: unknown): RecordValue | undefined {\n  return value !== null && typeof value === 'object' && !Array.isArray(value) ? value as RecordValue : undefined;\n}\nfunction count(value: unknown): number { return typeof value === 'number' && Number.isSafeInteger(value) && value >= 0 ? value : 0; }\nfunction text(value: unknown): string | undefined { return typeof value === 'string' ? value : undefined; }\n/** 파일 경로의 마지막 두 마디 */\nfunction tail(path: string): string { return path.split(/[\\\\/]/).filter(Boolean).slice(-2).join('/'); }\n/** 도구 호출 하나의 짧은 제목(진행 표시용): 도구 이름 + 짧은 대상. */\nfunction activityTitle(tool: string, input: RecordValue): string {\n  let target = '';\n  if (tool === 'Read' || tool === 'Edit' || tool === 'Write') target = tail(text(input.file_path) ?? '');\n  else if (tool === 'Grep' || tool === 'Glob') target = (text(input.pattern) ?? '').slice(0, 60);\n  else if (tool === 'Bash' || tool === 'PowerShell') target = (text(input.command) ?? '').split('\\n')[0].slice(0, 120);\n  return target ? `${tool} ${target}` : tool;\n}\n/** 도구 이름 → 활동 종류 대응표(한 곳). 표에 없는 도구는 'other'. */\nconst ACTIVITY_KIND: Record<string, WorkerActivityKind> = { Read: 'read', Grep: 'search', Glob: 'list', Bash: 'command', PowerShell: 'command', WebSearch: 'web', WebFetch: 'web',\n  Edit: 'edit', Write: 'edit', MultiEdit: 'edit', NotebookEdit: 'edit' };"],
  [44, "function relativeTo(directory: string, path: string): string {\n  const rel = relative(directory, path);\n  return rel && !rel.startsWith('..') && !isAbsolute(rel) ? rel : path;\n}"],
  [49, "function activityTarget(directory: string, input: RecordValue): string | undefined {\n  const file = text(input.file_path) ?? text(input.notebook_path);\n  const pattern = text(input.pattern);\n  const where = text(input.path);\n  const target = file ? relativeTo(directory, file) : pattern ? `${pattern}${where ? ` ${relativeTo(directory, where)}` : ''}` : text(input.command) ?? text(input.url) ?? text(input.query);\n  return target ? target.slice(0, DELEGATION_ACTIVITY_TARGET_MAX) : undefined;\n}\n/** tool_result 의 content 글(문자열이거나 text 조각 배열). 글이 아니면 undefined. */\nfunction resultText(content: unknown): string | undefined {\n  if (typeof content === 'string') return content;\n  if (!Array.isArray(content)) return undefined;\n  const parts = content.map(object).filter((part): part is RecordValue => part?.type === 'text' && typeof part.text === 'string');\n  return parts.length ? parts.map(part => part.text as string).join('\\n') : undefined;\n}\n/** 쓰기 작업자가 쓸 수 있는 파일 편집 도구와 확인된 입력 칸(대상 경로 칸 + 내용 칸). 모르는 칸이 오면 거절한다. */\nconst EDIT_TOOLS: Record<string, { paths: string[]; other: string[] }> = {\n  Edit: { paths: ['file_path'], other: ['old_string', 'new_string', 'replace_all'] },\n  Write: { paths: ['file_path'], other: ['content'] },\n  MultiEdit: { paths: ['file_path'], other: ['edits'] },\n  NotebookEdit: { paths: ['notebook_path'], other: ['new_source', 'cell_id', 'cell_type', 'edit_mode', 'cell_number'] },\n};\n/** 편집 도구 입력에서 대상 경로를 모두 뽑는다. 모르는 칸이 있거나 경로가 없으면 undefined. */\nfunction editPaths(tool: string, input: RecordValue): string[] | undefined {\n  const spec = EDIT_TOOLS[tool];\n  if (!spec) return undefined;\n  if (Object.keys(input).some(key => !spec.paths.includes(key) && !spec.other.includes(key))) return undefined;\n  const paths = spec.paths.map(key => input[key]);\n  return paths.every((path): path is string => typeof path === 'string' && path.length > 0) ? paths : undefined;\n}"],
  [81, "const SANDBOX_CACHE_MAX = 8;\nconst sandboxSupport = new Map<string, boolean>();"],
  [92, "function sandboxAvailable(pathEnv: string | undefined): boolean {\n  if (process.platform === 'darwin') return true;\n  if (process.platform !== 'linux') return false;\n  const key = pathEnv ?? '';\n  const known = sandboxSupport.get(key);\n  if (known !== undefined) return known;\n  const folders = key.split(delimiter).filter(Boolean);\n  const found = (name: string) => folders.some(folder => executable(join(folder, name)));\n  const verdict = found('bwrap') && found('socat');\n  if (sandboxSupport.size >= SANDBOX_CACHE_MAX) sandboxSupport.clear();\n  sandboxSupport.set(key, verdict);\n  return verdict;\n}"],
  [128, "function sameOrAncestor(tmp: string, root: string): boolean {\n  const rel = relative(tmp, root);\n  return rel === '' || (rel !== '..' && !rel.startsWith(`..${sep}`) && !isAbsolute(rel));\n}"],
  [143, "function workerBoundary(mode: WorkerMode, options: { shell: boolean; sandboxed: boolean; channel: boolean; web: boolean; scoped: boolean }): Boundary {\n  if (mode === 'check') return { read: { files: ['engine-rule'], shell: ['none'] }, write: { files: ['engine-rule'], shell: ['app'] }, shell: ['app'], network: { shell: ['app'], web: ['engine-rule'] } };\n  if (mode === 'write') return { read: { files: ['engine-rule'], shell: ['engine-rule'] }, write: { files: ['app'], shell: ['engine-rule'] }, shell: ['engine-rule'], network: { shell: ['engine-rule'], web: ['engine-rule'] } };\n  if (mode === 'generate') return { read: { files: ['engine-rule'], shell: ['engine-rule'] }, write: { files: ['engine-rule'], shell: ['engine-rule'] }, shell: ['engine-rule'], network: { shell: ['engine-rule'], web: ['engine-rule'] } };\n  const shellMeans = options.shell && options.sandboxed ? 'os' as const : 'engine-rule' as const;\n  return {\n    read: { files: ['engine-rule'], shell: [options.shell ? 'none' : 'engine-rule'] },\n    write: { files: ['engine-rule'], shell: [shellMeans] },\n    shell: options.shell && options.channel ? [shellMeans, 'app'] : [shellMeans],\n    network: { shell: [shellMeans], web: [!options.web ? 'engine-rule' : options.scoped ? 'app' : 'none'] },\n  };\n}"],
  [160, "export function workerPrompt(input: WorkerInput): string {\n  const T = engineText(ENGINE_TEXT.worker, input.instructionLanguage);\n  if (input.mode === 'check') return T.prompt(T.checkHow, input.task, input.answerLanguageLine ? `${input.answerLanguageLine}\\n\\n` : '');\n  if (input.mode === 'write') {\n    const W = engineText(MORE_ENGINE_TEXT.claudeWriteWorker, input.instructionLanguage);\n    return W.prompt(W.how, input.answerLanguageLine ? `${input.answerLanguageLine}\\n\\n` : '', input.task);\n  }\n  const how = input.mode === 'research' ? T.researchHow : T.generateHow;\n  return T.prompt(how, input.task, input.answerLanguageLine ? `${input.answerLanguageLine}\\n\\n` : '');\n}"],
];
for (const [start, source] of exact) {
  source.split('\n').forEach((line, i) => assert.equal(pinned[start + i - 1], line, `Lair line ${start + i}`));
}
const source = exact.map(([start, expected]) =>
  pinned.slice(start - 1, start - 1 + expected.split('\n').length).join('\n')).join('\n');
const compiled = stripTypeScriptTypes(source.replace('export function workerPrompt', 'function workerPrompt'));

const template = {
  check: ['확인', 'Check'], research: ['조사', 'Research'],
  generate: ['생성', 'Generate'], write: ['쓰기', 'Write'],
};
function fragments(mode, language) {
  return ['[' + template[mode][Number(language === 'en')] + ']\n', '\n<next>\n', '\n<end>'];
}
function promptFixture(language) {
  const render = (mode, first, second) => {
    const [a, b, c] = fragments(mode, language);
    return a + first + b + second + c;
  };
  return {
    checkHow: 'check', researchHow: 'research', generateHow: 'generate', how: 'write',
    prompt: render,
  };
}
let platform = 'linux';
const delimiter = ':';
let probe = () => false;
const oracle = new Function('relative', 'isAbsolute', 'sep', 'join', 'process', 'delimiter',
  'executable', 'engineText', 'ENGINE_TEXT', 'MORE_ENGINE_TEXT', 'DELEGATION_ACTIVITY_TARGET_MAX',
  compiled + '\nreturn {count, activityTitle, ACTIVITY_KIND, relativeTo, activityTarget, resultText, '
    + 'editPaths, EDIT_TOOLS, sandboxAvailable, sandboxSupport, sameOrAncestor, workerBoundary, workerPrompt};')(
  path.posix.relative, path.posix.isAbsolute, '/', (folder, name) => folder + '/' + name,
  { get platform() { return platform; } }, delimiter, p => probe(p),
  (_group, lang) => promptFixture(lang), {worker: 0}, {claudeWriteWorker: 0}, 500);

const hex = value => Buffer.from(value, 'utf8').toString('hex') || '-';
const encode = value => typeof value === 'string' ? hex(value) : Number(value);
const string = value => typeof value === 'string' ? value : '';
const scalar = value => value.replace(/[\uD800-\uDBFF]$/u, '');
const cases = [];
function add(op, args, expected, label = op) {
  cases.push({label, input: [op, ...args.map(encode)].join(' '), expected: String(expected)});
}

function title(tool, input) {
  const fields = { Read: 'file_path', Edit: 'file_path', Write: 'file_path', Grep: 'pattern',
    Glob: 'pattern', Bash: 'command', PowerShell: 'command' };
  add('tool_title', [tool, string(input[fields[tool]])], hex(scalar(oracle.activityTitle(tool, input))));
}

const kinds = ['other', 'read', 'search', 'list', 'command', 'web', 'edit'];
const tools = [...Object.keys(oracle.ACTIVITY_KIND), 'Unknown', '', 'constructor', '__proto__'];
for (const tool of tools) {
  const code = Object.hasOwn(oracle.ACTIVITY_KIND, tool) ? kinds.indexOf(oracle.ACTIVITY_KIND[tool]) : 0;
  add('activity_kind', [tool], code);
}

function target(dir, input) {
  const text = value => typeof value === 'string' ? value : undefined;
  add('activity_target', [dir, text(input.file_path) ?? string(input.notebook_path),
    string(input.pattern), string(input.path), text(input.command) ?? text(input.url) ?? string(input.query)],
    hex(scalar(oracle.activityTarget(dir, input) ?? '')));
}

function paths(dir, candidate) {
  const relative = oracle.relativeTo(dir, candidate);
  add('relative_to', [dir, candidate], relative === candidate ? 0 : Buffer.byteLength(candidate) - Buffer.byteLength(relative));
  add('same_or_ancestor', [dir, candidate], Number(oracle.sameOrAncestor(dir, candidate)));
}

function result(content) {
  const parts = Array.isArray(content) ? content.filter(p => p?.type === 'text'
    && typeof p.text === 'string' && !Array.isArray(p)).map(p => p.text) : [];
  const expected = oracle.resultText(content);
  add('result_text_join', [typeof content === 'string', string(content), parts.length, ...parts],
    expected === undefined ? 'N' : 'S' + hex(expected));
}

function edit(tool, input) {
  const spec = Object.hasOwn(oracle.EDIT_TOOLS, tool) ? oracle.EDIT_TOOLS[tool] : undefined;
  const keys = Object.keys(input);
  const file = spec ? string(input[spec.paths[0]]) : '';
  const expected = !spec ? 0 : oracle.editPaths(tool, input) ? 3
    : keys.some(key => !spec.paths.includes(key) && !spec.other.includes(key)) ? 1 : 2;
  add('edit_paths_ok', [tool, file, keys.length, ...keys], expected);
}

const modes = ['research', 'check', 'write', 'generate'];
function boundary(mode, flags) {
  const [shell, sandboxed, channel, web, scoped] = flags;
  const b = oracle.workerBoundary(modes[mode], {shell, sandboxed, channel, web, scoped});
  const digits = ['engine-rule', 'none', 'app', 'os'];
  const values = [b.read.files[0], b.read.shell[0], b.write.files[0], b.write.shell[0],
    b.shell[0], b.shell[1] ?? 'engine-rule', b.network.shell[0], b.network.web[0]];
  add('worker_boundary', [mode, ...flags],
    values.reduce((code, value, i) => code + digits.indexOf(value) * 4 ** i, 0));
}

function prompt(mode, language, answerLanguageLine, task) {
  const input = {mode: modes[mode], instructionLanguage: language, answerLanguageLine, task};
  add('worker_prompt', [mode, ...fragments(input.mode, language), answerLanguageLine, task],
    hex(oracle.workerPrompt(input)));
}

function sandbox(env, os, available) {
  platform = os;
  oracle.sandboxSupport.clear();
  probe = p => available.includes(p);
  const folders = (env ?? '').split(':').filter(Boolean);
  const found = tool => folders.some(folder => available.includes(folder + '/' + tool));
  add('sandbox_available', [['win32', 'darwin', 'linux'].indexOf(os), found('bwrap'), found('socat')],
    Number(oracle.sandboxAvailable(env)));
}

function dirs(env, win) {
  // The Linux oracle exposes the exact scan via the fake executable probe.
  let folders;
  if (win) {
    folders = env.split(';').filter(Boolean);
  } else {
    folders = [];
    platform = 'linux';
    oracle.sandboxSupport.clear();
    probe = p => { folders.push(p.slice(0, -6)); return false; };
    assert.equal(oracle.sandboxAvailable(env), false);
  }
  let cursor = 0;
  const ranges = [];
  for (const folder of folders) {
    const start = env.indexOf(folder, cursor);
    assert(start >= cursor);
    cursor = start + folder.length;
    ranges.push(Buffer.byteLength(env.slice(0, start)), Buffer.byteLength(env.slice(0, cursor)));
  }
  add('path_dirs', [env, win], [ranges.length, ...ranges].join(' '));
}

const fixedCounts = [0, 1, -1, 1.5, '33', null, Number.MAX_SAFE_INTEGER, Number.MAX_SAFE_INTEGER + 1, Infinity];
for (const value of fixedCounts) {
  const integer = typeof value === 'number' && Number.isInteger(value) && Math.abs(value) <= 2 ** 53;
  add('safe_count', [integer, integer ? value : 0], oracle.count(value));
}
for (const tool of tools) {
  title(tool, {});
  title(tool, {file_path: '/a//나\\😀///', pattern: '한'.repeat(59) + '😀!',
    command: 'x'.repeat(119) + '😀\nignored'});
  title(tool, {file_path: '///\\\\', pattern: 'x'.repeat(61), command: 'first\r\nsecond'});
}
for (const input of [{}, {file_path: '', notebook_path: '/a/n', query: 'q'}, {notebook_path: '/a/n'},
  {file_path: '/a/x', pattern: 'ignored'}, {pattern: 'p', path: '/a/q'}, {command: '', url: 'suppressed'},
  {file_path: 7, notebook_path: '/a/..name'}, {url: 'https://example.test'}, {query: '질문'},
  {command: 'x'.repeat(499) + '😀'}, {command: 'x'.repeat(500) + 'z'},
  {pattern: 'x'.repeat(499), path: '/a/y'}, {pattern: 'x'.repeat(498), path: '/a/😀'}]) {
  target('/a', input);
}
for (const [dir, file] of [['/', '/'], ['/', '/x'], ['/a', '/a'], ['/a', '/a/f'], ['/a', '/ab'],
  ['/a', '/'], ['/a', '/a/..name'], ['/한', '/한/😀'], ['/a', '/A/file']]) paths(dir, file);
for (const value of ['', 'x\n😀', null, {}, [], [{type: 'text', text: ''}],
  [{type: 'text', text: ''}, {type: 'image', text: 'x'}, {type: 'text', text: '끝'}],
  [null, {type: 'text', text: 10}]]) result(value);
for (const tool of tools) {
  const spec = Object.hasOwn(oracle.EDIT_TOOLS, tool) ? oracle.EDIT_TOOLS[tool] : undefined;
  edit(tool, {});
  if (!spec) continue;
  const file = spec.paths[0];
  for (const input of [{[file]: ''}, {[file]: 3}, {[file]: '/a/t'}, {[file]: '/a/t', extra: 1},
    {[file]: '/a/t', ...Object.fromEntries(spec.other.map(key => [key, null]))}]) edit(tool, input);
}
for (const os of ['win32', 'darwin', 'linux']) {
  for (const available of [[], ['/a/bwrap'], ['/b/socat'], ['/a/bwrap', '/b/socat']]) {
    sandbox(':/a::/b:', os, available);
  }
}
for (const env of ['', ':', ';', 'x', '::/한:/b::/b:', ';C:\\x;;D:\\한;']) {
  for (const win of [false, true]) dirs(env, win);
}
for (let mode = 0; mode < modes.length; mode++) {
  for (let bits = 0; bits < 32; bits++) boundary(mode, Array.from({length: 5}, (_, i) => Boolean(bits & (1 << i))));
  for (const lang of ['ko', 'en']) for (const answer of ['', '[App] ko']) prompt(mode, lang, answer, '🎯\n작업');
}

let state = Number(seedText) >>> 0;
function next() {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return state;
}
const pick = values => values[next() % values.length];
const sample = () => Array.from({length: next() % 135}, () => pick(['x', '😀', '한', '\n', ' ', '/', '\\'])).join('');
for (let i = 0; i < Number(randomText); i++) {
  switch (i % 10) {
    case 0: title(pick(tools), {file_path: sample(), pattern: sample(), command: sample()}); break;
    case 1: target('/a', pick([{pattern: sample(), path: '/a/한'}, {command: sample()}, {file_path: '/a/f'}])); break;
    case 2: paths(pick(['/', '/a', '/ab', '/한']), pick(['/a/..f', '/a', '/ab/f', '/한/😀', '/한'])); break;
    case 3: result([{type: 'text', text: sample()}, {type: 'image', text: sample()}, {type: 'text', text: sample()}]); break;
    case 4: edit(pick(tools), pick([{file_path: '/a/t'}, {notebook_path: '/b/n', cell_id: 1}, {wrong: true}])); break;
    case 5: dirs(sample() + pick(['::/a::', ';;d:;']), Boolean(next() & 1)); break;
    case 6: prompt(next() % 4, pick(['ko', 'en']), pick(['', '한국어']), sample()); break;
    case 7: sandbox('/한:/b', pick(['linux', 'win32', 'darwin']), pick([[], ['/한/socat', '/b/bwrap']])); break;
    case 8: add('activity_kind', [sample()], 0); break;
    case 9: {
      const bits = next();
      boundary(next() % 4, Array.from({length: 5}, (_, j) => Boolean(bits & (1 << j))));
      break;
    }
  }
}
process.stdout.write(JSON.stringify(cases));
