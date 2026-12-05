import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const [source, out, count = '3000', seed = '1'] = process.argv.slice(2);
const lines = readFileSync(source, 'utf8').replace(/\r\n/g, '\n').split('\n');
assert.equal(lines.length, 412);
const selected = [];
for (const [start, excerpt] of PINNED()) {
  for (const [offset, line] of excerpt.entries()) {
    const n = start + offset;
    assert.equal(lines[n - 1], line, 'Lair 50cca85c source line ' + n);
    selected.push(lines[n - 1]);
  }
}
const oracle = resolve(out + '.ts');
writeFileSync(oracle, [
  'import { resolve, sep } from "node:path";',
  'const ACTIVITY_LIMIT = 200;',
  'const wire = (key: string, args?: unknown) => ({key, args});',
  'const shellDelegationMark = () => undefined;',
  'const browserInputForDisplay = () => undefined;',
  'const appActionInputForDisplay = () => undefined;',
  ...selected,
  '  const browserI18n = () => ({});',
  '  return {describe, put, dropped, entries, close: () => { closed = true; }};',
  '}',
  'export {titleOf, titleCut, headOf, tailOf, patchText, webEventOf, TITLE_LIMIT, DETAIL_LIMIT};',
].join('\n'));
const L = await import(pathToFileURL(oracle).href);

const rows = [];
const hex = s => Buffer.from(s, 'utf8').toString('hex') || '-';
const atom = x => typeof x === 'string' ? hex(x) : typeof x === 'boolean' ? Number(x) : x;
const encode = x => Array.isArray(x) ? (x.map(atom).join(',') || '_') : atom(x);
const clean = s => s.replace(/^[\uDC00-\uDFFF]|[\uD800-\uDBFF]$/g, '');
function row(entry, args, native, expected = native, kd = '-') {
  assert.notEqual(expected, undefined, entry);
  assert.ok(kd !== '-' || Object.is(expected, native), entry);
  rows.push([entry, encode(expected), kd, ...args.map(encode)].join('\t'));
}
const trim = s => s.replace(/^[\t-\r ]+|[\t-\r ]+$/g, '');
const first = s => s.split('\n')[0];
const asciiLines = s => s.split('\n').map(trim).filter(Boolean);
function titleSpec(s) {
  const title = (asciiLines(s)[0] ?? '').replace(/^#+[\t-\r ]*/, '').replace(/^\*\*(.+)\*\*$/, '$1');
  return title.length > L.TITLE_LIMIT ? clean(title.slice(0, L.TITLE_LIMIT)) + '…' : title;
}
function textCase(s) {
  const t = L.titleOf(s);
  const v = titleSpec(s);
  const splitPair = /[\uD800-\uDBFF]…$/.test(t);
  row('title_range', [s], t, v, t === v ? '-' : splitPair && t.replace(/[\uD800-\uDBFF]…$/, '…') === v ? 'KD-2' : 'KD-1');
  const lines = asciiLines(s);
  const cut = lines.length > 1 || (lines[0]?.length ?? 0) > L.TITLE_LIMIT;
  row('title_cut', [s], L.titleCut(s), cut, cut === L.titleCut(s) ? '-' : 'KD-1');
  for (const [entry, value] of [['head_len', L.headOf(s)], ['tail_start', L.tailOf(s)]]) {
    const native = value.detail ?? '';
    const expected = clean(native);
    row(entry, [s], native, expected, native === expected ? '-' : 'KD-2');
  }
  const queried = L.webEventOf('id', 'WebSearch', {query:s}, {}, undefined).query ?? '';
  row('query_end', [s], queried, clean(queried), queried === clean(queried) ? '-' : 'KD-2');
}
function files(content) {
  const made = L.fileChangeOf('Write', {file_path:'p', content}, {type:'create'});
  row('created_line_count', [content], made.added);
  row('created_text_diff', [content], made.diff);
  row('created_end', [content], Buffer.byteLength(content.replace(/\n$/, '')));
  row('prefix_lines', [content, false], L.proposedChangeParts('Write', {content})[2].slice(1));
  row('prefix_lines', [content, true], L.proposedChangeParts('Edit', {old_string:content})[2].slice(1, -'\n+'.length));
}
function patch(hunks) {
  const headers = [], ends = [], flat = [];
  for (const hunk of hunks) {
    if (!hunk || typeof hunk !== 'object' || Array.isArray(hunk)) continue;
    headers.push(...['oldStart','oldLines','newStart','newLines'].map(k => String(hunk[k] ?? '?')));
    if (Array.isArray(hunk.lines)) flat.push(...hunk.lines.filter(s => typeof s === 'string'));
    ends.push(flat.length);
  }
  const {diff, added, removed} = L.patchText(hunks);
  row('patch_added', [flat], added);
  row('patch_removed', [flat], removed);
  row('patch_diff', [headers, flat, ends], diff);
}
function result(items) {
  const kinds = [], values = [];
  for (const item of items) {
    if (item && typeof item === 'object' && !Array.isArray(item)) {
      const hasText = typeof item.text === 'string';
      const hasType = typeof item.type === 'string';
      kinds.push(hasText ? 1 : hasType ? 2 : 0);
      values.push(hasText ? item.text : hasType ? item.type : '');
    }
  }
  row('result_text', [kinds, values], L.resultText(items));
}
const act = L.createClaudeActivity(() => {}, () => {}, '/plan');
function tool(name) {
  const a = act.describe(name, {});
  const classes = {'web-search':7, agent:8, plan:9, tool:0};
  const file = a.kind === 'file-change' ? name === 'NotebookEdit' ? 6 : 5 : undefined;
  const command = a.kind === 'command' ? ({read:2,search:3,list:4,undefined:1})[a.action] ?? 1 : undefined;
  const inherited = Object.hasOwn(Object.prototype, name);
  row('tool_class', [name], file ?? command ?? classes[a.kind], inherited ? 0 : file ?? command ?? classes[a.kind], inherited ? 'KD-3' : '-');
  row('asks_user', [name], a.asksUser);
  for (const inside of [true,false]) for (const present of [true,false]) {
    const file_path = present ? (inside ? '/plan/file' : '/other/file') : '';
    const described = act.describe(name, {file_path});
    row('plan_file', [name, inside, present], described.titleI18n?.key === 'wireWork.activity.planFileWriting');
  }
}
function pathCase(path) {
  const image = act.describe('Read', {file_path:path}).imagePath === path;
  row('is_image_path', [path], image);
}
function todo(todos) {
  const a = act.describe('TodoWrite', {todos});
  const normalized = todos.filter(t => t && typeof t === 'object' && !Array.isArray(t));
  const statuses = normalized.map(t => typeof t.status === 'string' ? t.status : '');
  const contents = normalized.map(t => typeof t.content === 'string' ? t.content : '');
  row('todo_done', [statuses], a.titleI18n.args.done);
  // For long details the bounded head is independently covered by head_len.
  const marks = {completed:'[x]', in_progress:'[>]'};
  const inherited = statuses.some(s => Object.hasOwn(Object.prototype, s));
  const detail = statuses.map((s,i) => (Object.hasOwn(marks, s) ? marks[s] : '[ ]') + ' ' + contents[i]).join('\n');
  assert.ok(!a.truncated);
  row('todo_detail', [statuses, contents], a.detail ?? '', inherited ? detail : a.detail ?? '', inherited ? 'KD-3' : '-');
}
function why(reason, next) {
  const a = act.describe('mcp__lair_app__restart_and_continue', {reason,next});
  const raw = reason.trim() || first(next.trim());
  const expected = trim(reason) || first(trim(next));
  assert.equal(a.titleI18n.args.text, L.titleOf(raw));
  row('why_range', [reason,next], raw, expected, raw === expected ? '-' : 'KD-1');
  const delegated = act.describe('mcp__lair_app__delegate', {task:next});
  assert.equal(delegated.titleI18n.args.text, L.titleOf(first(next)));
  row('first_line_end', [next,0,Buffer.byteLength(next)], Buffer.byteLength(first(next)));
}
function web(name, input, block, detail) {
  const a = L.webEventOf('id', name, input, block, detail);
  const search = name === 'WebSearch';
  const hasCode = Number.isInteger(detail?.code);
  const hasURL = typeof input.url === 'string' && !!input.url;
  const failed = block.is_error === true;
  const results = Array.isArray(detail?.results);
  const nonempty = results && detail.results.some(g => Array.isArray(g?.content) && g.content.some(i => i && typeof i.url === 'string' && i.url));
  const status = {failed:1,unknown:2,empty:3,ok:4};
  row('web_status', [search,failed,hasURL,results,nonempty,hasCode,hasCode && detail.code >= 400], a ? status[a.status] : 0);
  if (!search) {
    row('keep_final_url', [failed,hasURL ? input.url : '',typeof detail?.url === 'string' ? detail.url : ''], !!a?.finalUrl);
    row('keep_web_code', [failed,hasURL,hasCode], a?.code !== undefined);
  }
  if (!failed && !search && a?.status === 'failed') {
    const expected = clean(a.error);
    row('web_code_error', [String(detail.code),typeof detail.codeText === 'string' ? detail.codeText : ''], a.error, expected, a.error === expected ? '-' : 'KD-2');
  }
  if (failed && a) {
    const s = L.resultText(block.content);
    const raw = s.replace(/^Error:\s*/, '').slice(0,200);
    const ascii = s.replace(/^Error:[\t-\r ]*/, '').slice(0,200);
    const expected = clean(ascii);
    assert.equal(a.error, raw || '도구 오류');
    row('web_error_range', [s], raw, expected, raw === expected ? '-' : raw === ascii ? 'KD-2' : 'KD-1');
  }
}
function gate(closed, known, dropped, size, droppedSize) {
  const events = [];
  const a = L.createClaudeActivity(e => events.push(e), () => {});
  if (closed) a.close();
  Object.defineProperty(a.entries, 'size', {value:size});
  Object.defineProperty(a.dropped, 'size', {value:droppedSize});
  if (known) a.entries.set('id', {});
  if (dropped) a.dropped.add('id');
  a.put({id:'id'});
  const code = !events.length ? 0 : events[0].kind === 'activity' ? 1 : !dropped && a.dropped.has('id') ? 2 : 3;
  row('put_code', [closed,known,dropped,size,droppedSize], code);
}
function prior(p, c) {
  const a = L.createClaudeActivity(() => {}, () => {});
  a.put({id:'id', ...(p ? {noteId:'old', shellDelegation:'old'} : {})});
  a.put({id:'id', ...(c ? {noteId:'new', shellDelegation:'new'} : {})});
  assert.equal(a.entries.get('id').noteId, a.entries.get('id').shellDelegation);
  row('keep_prior', [p,c], a.entries.get('id').noteId === 'old');
}
function fields(bits) {
  const input = {};
  for (const [i,k] of ['file_path','notebook_path','path'].entries()) if (bits & (1 << i)) input[k] = String(i + 1);
  const have = [1,2,4].map(i => !!(bits & i));
  row('file_field', have, Number(L.fileOf(input)));
  const result = bits & 8 ? {filePath:'4'} : {};
  row('change_field', [!!(bits & 8), ...have], Number(L.fileChangeOf('Edit', input, result)?.path ?? '0'));
}
function proposed(tool, replacements, mode, cell) {
  const input = {file_path:'p',content:'plus',old_string:'minus',new_string:'plus',
    replace_all:replacements[0],edit_mode:mode ? 'mode' : '',cell_id:cell ? 'cell' : '',
    new_source:'plus',edits:replacements.map(replace_all => ({replace_all,old_string:'minus',new_string:'plus'}))};
  const parts = L.proposedChangeParts(tool,input);
  const pairs = [];
  let index = -1;
  for (const p of parts) {
    let code;
    if (typeof p === 'string') {
      if (p === 'p\n') code = 0;
      else if (p === '\n+plus') code = 2;
      else if (p === '\n-minus') code = 5;
      else if (p === '\n-minus\n+plus') { pairs.push(5, Math.max(0,index)); code = 2; }
      else if (p === '\n\n') { code = 6; index++; }
      else if (p === ' · cell\n+plus') { pairs.push(9,0); code = 2; }
      else if (p === '\n') code = 11;
      else if (p === 'p\n' + JSON.stringify(input,null,2)) {
        pairs.push(0,0,10,0);
        continue;
      } else throw Error('Unmapped proposal part ' + p);
    } else {
      code = {fileWrite:1,edit:3,allMatches:4,editNth:7,notebookCell:8,notebookEdit:11}[p.key.split('.').at(-1)];
      assert.notEqual(code, undefined, JSON.stringify(p));
      if (code === 7) { if (index < 0) index = 0; assert.equal(p.args.n, index + 1); }
    }
    pairs.push(code, Math.max(0,index));
  }
  row('proposed_parts', [tool,replacements.map(v => Number(v === true)),mode,cell], pairs);
}

// Seeded inputs mix boundary fixtures with independent field and text variations.
let state = Number(seed) >>> 0;
const rand = n => ((state = (Math.imul(state,1664525) + 1013904223) >>> 0) >>> 8) % n;
const pick = xs => xs[rand(xs.length)];
const names = ['Bash','PowerShell','Read','Grep','Glob','LS','Write','Edit','MultiEdit','NotebookEdit','WebSearch','WebFetch',
  'Task','Agent','TodoWrite','ExitPlanMode','TaskCreate','TaskUpdate','AskUserQuestion','mcp__lair_app__delegate',
  'mcp__lair_app__restart_and_continue','constructor','__proto__','toString','Unknown','bash','mcp__server__tool',''];
const fragments = ['', 'x', ' ', '\t', '\r', '\n', '\r\n', 'é','한','😀','\u00a0','\uFEFF','\u2028','\u2029','#','**','+','-'];
row('title_limit',[],L.TITLE_LIMIT);
row('detail_limit',[],L.DETAIL_LIMIT);
row('error_limit',[],L.webEventOf('id','WebSearch',{}, {is_error:true,content:'x'.repeat(201)},undefined).error.length);
const imageBound = [4095,4096,4097].filter(n => act.describe('Read',{file_path:'x'.repeat(n-4)+'.png'}).imagePath).at(-1);
row('image_limit',[],imageBound);
for (const name of names) tool(name);
for (let i=0;i<16;i++) fields(i);
for (const result of [undefined, '', 'result']) for (const input of [undefined, '', 'input']) {
  const a = L.fileChangeOf('Write', {path:'p',content:input}, {type:'create',content:result});
  // Probe empty-but-present precedence with a distinct fallback.
  const fromResult = L.fileChangeOf('Write', {path:'p',content:'input'}, {type:'create',content:result}).diff !== '+input';
  const fromInput = L.fileChangeOf('Write', {path:'p',content:input || (input === '' ? 'input' : undefined)}, {type:'create'}).diff === '+input';
  assert.equal(a.diff, result === undefined ? (input ? '+input' : '') : result ? '+result' : '');
  row('created_content_field',[result !== undefined,input !== undefined],fromResult ? 1 : fromInput ? 2 : 0);
}
for (const explicit of [false,true]) for (const write of [false,true]) for (const exists of [false,true]) for (const nil of [false,true]) {
  if (!exists && (explicit || nil)) continue;
  const result = exists ? {type:explicit ? 'create' : 'update',originalFile:nil ? null : ''} : undefined;
  row('is_created',[explicit,write,exists,nil],L.fileChangeOf(write?'Write':'Edit',{path:'p'},result).created);
}
for (const name of ['Write','Edit','MultiEdit','NotebookEdit','Other']) {
  for (const replacements of [[],[false],[true],[true,'true',false,true]]) {
    for (const mode of [true,false]) for (const cell of [true,false]) proposed(name,replacements,mode,cell);
  }
}
for (const closed of [false,true]) for (const known of [false,true]) for (const dropped of [false,true]) {
  for (const size of [199,200,201]) for (const d of [9999,10000,10001]) gate(closed,known,dropped,size,d);
}
for (const p of [true,false]) for (const c of [true,false]) prior(p,c);
for (const s of [...fragments,'\n\n',' \r\n## **hi** \r\n','**a\rb**','**a\u2028b**','**a\u2029b**','**😀**','****','###','x\n y','x\n \t','x\r\ny','x\0']) {
  textCase(s);
  files(s);
  why(s,' \tfirst\r\n second  ');
}
for (const cap of [200,300,2000,4096]) {
  for (const delta of [-1,0,1]) {
    const n = cap + delta;
    for (const s of ['x'.repeat(n),'한'.repeat(n),'😀'.repeat(Math.floor(n/2)) + 'x'.repeat(n%2),
      'x'.repeat(n-1)+'😀','😀'+'x'.repeat(n-1)]) textCase(s);
    for (const c of ['x','한','😀']) {
      const width = c.length;
      pathCase(c.repeat(Math.floor((n-4)/width)) + 'x'.repeat((n-4)%width) + '.PnG');
    }
  }
}
for (const s of ['a.png','x.JPG','x.JPEG','a.gif','a.bmp','a.webp','.png','no','x.png\n','x.png\r','x.png\0','x\0.png','x.Kpg']) pathCase(s);
for (const hunks of [[],[{}],[{},{}],[null,[],{oldStart:0,oldLines:false,lines:['+',null,'-x','', '🤖', ' context']}]]) patch(hunks);
result([null, [], {text:'' ,type:'ignored'}, {type:''}, {type:'image'}, {text:'  '},{text:'x\n'},{}]);
todo([null, {}, [], {status:'completed',content:'A'},{status:'in_progress',content:'B'},{status:'pending'}, {status:'constructor'}]);
for (const detail of [undefined,{}, {results:123},{results:[]},{results:[{content:[null,{}, {url:'u'}]}]},
  {code:399, url:'v'}, {code:400, codeText:'x'.repeat(195)+'😀', url:'u'},
  {code:1e21,codeText:'Unusual'}, {code:'400', url:'v'}]) {
  for (const name of ['WebSearch','WebFetch']) for (const url of ['', 'u']) {
    web(name,{query:'q',url},{},detail);
    for (const content of ['', 'Error:\u00A0a','Error: ', 'Error: '+'x'.repeat(199)+'😀']) web(name,{url},{is_error:true,content},detail);
  }
}
for (let i=0;i<Number(count);i++) {
  const s = Array.from({length:rand(35)}, () => pick(fragments)).join('');
  textCase(s);
  files(s);
  why(pick(fragments),s);
  tool(pick(names));
  pathCase(s+pick(['.ok','.PNG','.weBP','']));
  const items = Array.from({length:rand(8)}, () => pick([null,[],{}, {text:pick(fragments)}, {type:pick(fragments)}]));
  result(items);
  todo(items.map(x => x && {status:pick(['completed','in_progress','pending','toString','other']),content:x.text}));
  patch([{oldStart:rand(50),lines:[s, '', '+'+s, '-'+s, 42]}, {newLines:rand(50),lines:[pick(fragments)]}]);
  proposed(pick(names),Array.from({length:rand(8)},()=>pick([true,false,'true'])),!!rand(2),!!rand(2));
  web(pick(['WebSearch','WebFetch']),{url:pick(['',s,'url']),query:s},
    {is_error:!rand(3),content:items},pick([undefined,{results:[]},{code:rand(700),codeText:s,url:'next'}]));
}

writeFileSync(out, rows.join('\n')+'\n');
console.log(rows.length + ' cases from Lair 50cca85c');

// Verbatim excerpts from the pinned source, in original order.
function PINNED() {
  return [
    [11, [
      "const TITLE_LIMIT = 300;",
      "const DETAIL_LIMIT = 2000;",
    ]],
    [14, [
      "type RecordValue = Record<string, unknown>;",
      "type ToolUse = { name: string; input: RecordValue; startedAt: number; provisional?: boolean; settled?: boolean };",
    ]],
    [18, [
      "function object(value: unknown): RecordValue | undefined {",
      "  return value !== null && typeof value === 'object' && !Array.isArray(value) ? value as RecordValue : undefined;",
      "}",
      "function text(value: unknown): string | undefined { return typeof value === 'string' ? value : undefined; }",
      "function records(value: unknown): RecordValue[] {",
      "  return Array.isArray(value) ? value.map(object).filter((entry): entry is RecordValue => Boolean(entry)) : [];",
      "}",
      "function now(): string { return new Date().toISOString(); }",
      "",
      "function titleOf(value: string): string {",
      "  const first = value.split(/\\r?\\n/).map(line => line.trim()).find(Boolean) ?? '';",
      "  const line = first.replace(/^#+\\s*/, '').replace(/^\\*\\*(.+)\\*\\*$/, '$1');",
      "  return line.length > TITLE_LIMIT ? `${line.slice(0, TITLE_LIMIT)}…` : line;",
      "}",
      "/** 제목으로 줄이면서 잘렸는가(여러 줄이거나 길이 한도를 넘음). 새 명령 항목에 표시로 남긴다. */",
      "function titleCut(value: string): boolean {",
      "  const lines = value.split(/\\r?\\n/).map(line => line.trim()).filter(Boolean);",
      "  return lines.length > 1 || (lines[0]?.length ?? 0) > TITLE_LIMIT;",
      "}",
      "function headOf(value: string): Pick<Activity, 'detail' | 'truncated'> {",
      "  if (!value) return {};",
      "  return value.length > DETAIL_LIMIT ? { detail: value.slice(0, DETAIL_LIMIT), truncated: true } : { detail: value };",
      "}",
      "function tailOf(value: string): Pick<Activity, 'detail' | 'truncated'> {",
      "  if (!value) return {};",
      "  return value.length > DETAIL_LIMIT ? { detail: value.slice(-DETAIL_LIMIT), truncated: true } : { detail: value };",
      "}",
      "function json(value: unknown): string {",
      "  if (value === undefined || value === null) return '';",
      "  if (typeof value === 'string') return value;",
      "  try { return JSON.stringify(value, null, 2) ?? ''; } catch { return ''; }",
      "}",
      "/** 도구 결과의 글 조각만 모은다. 그림 등은 종류만 남긴다. */",
      "export function resultText(value: unknown): string {",
      "  if (typeof value === 'string') return value;",
      "  return records(value).map(item => text(item.text) ?? (typeof item.type === 'string' ? `[${item.type}]` : '')).filter(Boolean).join('\\n');",
      "}",
    ]],
    [57, [
      "export const COMMAND_TOOLS = new Set(['Bash', 'PowerShell']);",
      "/** 파일을 바꾸는 도구 */",
      "export const FILE_TOOLS = new Set(['Write', 'Edit', 'MultiEdit', 'NotebookEdit']);",
      "const READ_ACTION: Record<string, Activity['action']> = { Read: 'read', Grep: 'search', Glob: 'list', LS: 'list' };",
      "// 진행 줄 접기 판정이 보는 칸 asksUser 의 정본(src/logic/narration.ts). 묻거나 계획·새로 시작을 넘기는 도구 이름.",
      "const ASKS_USER_TOOLS: ReadonlySet<string> = new Set(['AskUserQuestion', 'ExitPlanMode', 'mcp__lair_app__restart_and_continue']);",
      "",
      "/** 파일 도구 입력에서 바꿀 파일 경로 */",
      "export function fileOf(input: RecordValue): string {",
      "  return text(input.file_path) ?? text(input.notebook_path) ?? text(input.path) ?? '';",
      "}",
      "",
      "/** 변경 한 덩어리(structuredPatch)를 통합 diff 모양 글로 옮기고 줄 수를 센다. */",
      "function patchText(value: unknown): { diff: string; added: number; removed: number } {",
      "  let added = 0;",
      "  let removed = 0;",
      "  const parts: string[] = [];",
      "  for (const hunk of records(value)) {",
      "    const lines = Array.isArray(hunk.lines) ? hunk.lines.filter((line): line is string => typeof line === 'string') : [];",
      "    for (const line of lines) {",
      "      if (line.startsWith('+')) added += 1;",
      "      else if (line.startsWith('-')) removed += 1;",
      "    }",
      "    parts.push(`@@ -${String(hunk.oldStart ?? '?')},${String(hunk.oldLines ?? '?')} +${String(hunk.newStart ?? '?')},${String(hunk.newLines ?? '?')} @@`, ...lines);",
      "  }",
      "  return { diff: parts.join('\\n'), added, removed };",
      "}",
      "",
      "/**",
      " * 파일 도구 결과가 알린 이번 변경. 새 파일은 내용 전체를 추가로 센다. 줄 수는 도구 호출마다 Claude가 알린 변경 덩어리의",
      " * 합이라, 같은 줄을 여러 번 고치면 턴 전체 diff보다 크게 셀 수 있다(같은 문서 6번).",
      " */",
      "export function fileChangeOf(tool: string, input: RecordValue, result: RecordValue | undefined):",
      "  { path: string; created: boolean; diff: string; added: number; removed: number } | undefined {",
      "  const path = text(result?.filePath) ?? fileOf(input);",
      "  if (!path) return undefined;",
      "  const created = result?.type === 'create' || (tool === 'Write' && result !== undefined && result.originalFile === null);",
      "  if (created) {",
      "    const content = text(result?.content) ?? text(input.content) ?? '';",
      "    const lines = content ? content.replace(/\\n$/, '').split('\\n') : [];",
      "    return { path, created, diff: lines.map(line => `+${line}`).join('\\n'), added: lines.length, removed: 0 };",
      "  }",
      "  const patch = patchText(result?.structuredPatch);",
      "  return { path, created: false, ...patch };",
      "}",
    ]],
    [107, [
      "export function proposedChangeParts(tool: string, input: RecordValue): Array<string | WireText> {",
      "  const path = fileOf(input);",
      "  const plus = (value: string) => value.split('\\n').map(line => `+${line}`).join('\\n');",
      "  const minus = (value: string) => value.split('\\n').map(line => `-${line}`).join('\\n');",
      "  const all = (replace: unknown): WireText[] => replace === true ? [wire('wireExtra.approval.allMatches')] : [];",
      "  if (tool === 'Write') return [`${path}\\n`, wire('wireExtra.approval.fileWrite'), `\\n${plus(text(input.content) ?? '')}`];",
      "  if (tool === 'Edit') return [`${path}\\n`, wire('wireExtra.approval.edit'), ...all(input.replace_all), `\\n${minus(text(input.old_string) ?? '')}\\n${plus(text(input.new_string) ?? '')}`];",
      "  if (tool === 'MultiEdit') {",
      "    return [`${path}\\n`, ...records(input.edits).flatMap((edit, index) => [...(index ? ['\\n\\n'] : []), wire('wireExtra.approval.editNth', { n: index + 1 }),",
      "      ...all(edit.replace_all), `\\n${minus(text(edit.old_string) ?? '')}\\n${plus(text(edit.new_string) ?? '')}`])];",
      "  }",
      "  if (tool === 'NotebookEdit') {",
      "    const mode = text(input.edit_mode);",
      "    return [`${path}\\n`, mode ? wire('wireExtra.approval.notebookCell', { mode }) : wire('wireExtra.approval.notebookEdit'),",
      "      `${input.cell_id ? ` · ${String(input.cell_id)}` : ''}\\n${plus(text(input.new_source) ?? '')}`];",
      "  }",
      "  return [`${path}\\n${json(input)}`];",
      "}",
    ]],
    [136, [
      "function webEventOf(itemId: string, name: string, input: RecordValue, block: RecordValue, detail: RecordValue | undefined): EngineWebEvent | undefined {",
      "  const failedText = block.is_error === true ? (resultText(block.content).replace(/^Error:\\s*/, '').slice(0, 200) || '도구 오류') : undefined;",
      "  if (name === 'WebSearch') {",
      "    const query = text(input.query)?.slice(0, 300);",
      "    if (failedText !== undefined) return { kind: 'web', itemId, action: 'search', ...(query ? { query } : {}), status: 'failed', error: failedText };",
      "    if (!detail || !Array.isArray(detail.results)) return { kind: 'web', itemId, action: 'search', ...(query ? { query } : {}), status: 'unknown' };",
      "    const results: Array<{ url: string; title?: string }> = [];",
      "    for (const group of detail.results) {",
      "      for (const item of records(object(group)?.content)) {",
      "        const url = text(item.url);",
      "        if (!url) continue;",
      "        const title = text(item.title);",
      "        results.push({ url, ...(title ? { title } : {}) });",
      "      }",
      "    }",
      "    return { kind: 'web', itemId, action: 'search', ...(query ? { query } : {}), ...(results.length ? { results } : {}), status: results.length ? 'ok' : 'empty' };",
      "  }",
      "  const url = text(input.url);",
      "  if (!url) return undefined;",
      "  if (failedText !== undefined) return { kind: 'web', itemId, action: 'open', url, status: 'failed', error: failedText };",
      "  if (!detail) return { kind: 'web', itemId, action: 'open', url, status: 'unknown' };",
      "  const code = typeof detail.code === 'number' && Number.isInteger(detail.code) ? detail.code : undefined;",
      "  const finalUrl = text(detail.url);",
      "  const base = { kind: 'web' as const, itemId, action: 'open' as const, url, ...(finalUrl && finalUrl !== url ? { finalUrl } : {}), ...(code !== undefined ? { code } : {}) };",
      "  if (code === undefined) return { ...base, status: 'unknown' };",
      "  if (code >= 400) return { ...base, status: 'failed', error: `${code}${text(detail.codeText) ? ` ${text(detail.codeText)}` : ''}`.slice(0, 200) };",
      "  return { ...base, status: 'ok' };",
      "}",
    ]],
    [182, [
      "export function inFolder(folder: string, path: string): boolean {",
      "  const root = resolve(folder);",
      "  const target = resolve(path);",
      "  return target !== root && target.startsWith(root.endsWith(sep) ? root : `${root}${sep}`);",
      "}",
    ]],
    [189, [
      "export function createClaudeActivity(emit: (event: ActivityEvent) => void, onFile: (path: string) => void, planFolder?: string): ClaudeActivity {",
      "  const entries = new Map<string, Activity>();",
      "  // settled: 결과까지 받은 도구. 입력 전문은 결과 처리 뒤 버리고 이름·시작 시각만 남긴다(출력 합계 한도를 없앤 B-47 감사 필수 2).",
      "  const uses = new Map<string, ToolUse>();",
      "  const dropped = new Set<string>();",
      "  const files = new Map<string, FileChangeSummary>();",
      "  let filesDropped = 0;",
      "  let notices = 0;",
      "  let closed = false;",
      "",
      "  function put(activity: Activity): void {",
      "    if (closed) return;",
      "    if (!entries.has(activity.id)) {",
      "      if (dropped.has(activity.id)) return;",
      "      if (entries.size >= ACTIVITY_LIMIT) {",
      "        if (dropped.size < 10_000) dropped.add(activity.id);",
      "        emit({ kind: 'activity-dropped' });",
      "        return;",
      "      }",
      "    }",
      "    // 도구 기록은 결과가 와도 속한 설명 번호를 잃지 않는다(감사 K2).",
      "    const prior = entries.get(activity.id);",
      "    if (prior?.noteId && !activity.noteId) activity = { ...activity, noteId: prior.noteId };",
      "    // 셸 위임 표지(B-51)도 결과 갱신이 지우지 않는다.",
      "    if (prior?.shellDelegation && !activity.shellDelegation) activity = { ...activity, shellDelegation: prior.shellDelegation };",
      "    entries.set(activity.id, activity);",
      "    emit({ kind: 'activity', activity: { ...activity } });",
      "  }",
    ]],
    [218, [
      "  function describe(name: string, input: RecordValue, state: 'running' | 'done' | 'failed' = 'running'): Pick<Activity, 'kind' | 'action' | 'title' | 'titleI18n' | 'titleCut' | 'detail' | 'truncated' | 'shellDelegation' | 'imagePath' | 'asksUser'> {",
      "    return { ...describeBody(name, input, state), asksUser: ASKS_USER_TOOLS.has(name) };",
      "  }",
      "",
      "  function describeBody(name: string, input: RecordValue, state: 'running' | 'done' | 'failed'): Omit<ReturnType<typeof describe>, 'asksUser'> {",
      "    if (COMMAND_TOOLS.has(name)) {",
      "      const raw = text(input.command);",
      "      const command = raw ?? name;",
      "      // 셸 위임 표지(B-51): 잘린 제목이 아니라 엔진이 준 원래 명령으로 판정한다.",
      "      const shellDelegation = raw ? shellDelegationMark(raw) : undefined;",
      "      return { kind: 'command', title: titleOf(command), titleCut: titleCut(command), ...(shellDelegation ? { shellDelegation } : {}) };",
      "    }",
      "    const action = READ_ACTION[name];",
      "    if (action) {",
      "      const target = name === 'Read' ? fileOf(input) : [text(input.pattern), text(input.path)].filter(Boolean).join(' · ');",
      "      // 그림 파일을 읽었으면 진행 기록이 작게 미리 보인다(경로는 4,096자 이하·NUL 없음만).",
      "      const image = name === 'Read' && target.length <= 4096 && !target.includes('\\0') && /\\.(png|jpe?g|gif|webp|bmp)$/i.test(target) ? target : undefined;",
      "      return { kind: 'command', action, title: titleOf(target || name), titleCut: titleCut(target || name), ...(image ? { imagePath: image } : {}) };",
      "    }",
      "    if (FILE_TOOLS.has(name)) {",
      "      const file = fileOf(input);",
      "      if (planFolder && name !== 'NotebookEdit' && file && inFolder(planFolder, file)) {",
      "        return { kind: 'file-change', title: state === 'running' ? '계획 파일을 쓰는 중' : state === 'done' ? '계획 파일을 썼어' : '계획 파일을 쓰지 못했어',",
      "          titleI18n: wire(state === 'running' ? 'wireWork.activity.planFileWriting' : state === 'done' ? 'wireWork.activity.planFileWrote' : 'wireWork.activity.planFileFailed') };",
      "      }",
      "      return { kind: 'file-change', title: titleOf(file || name) };",
      "    }",
      "    if (name === 'WebSearch') return { kind: 'web-search', title: titleOf(text(input.query) ?? '') };",
      "    if (name === 'WebFetch') return { kind: 'web-search', title: titleOf(text(input.url) ?? '') };",
      "    if (name === 'Task' || name === 'Agent') {",
      "      const prompt = text(input.prompt) ?? '';",
      "      return { kind: 'agent', title: titleOf(text(input.description) ?? prompt ?? name), ...headOf(prompt) };",
      "    }",
      "    if (name === 'TodoWrite') {",
      "      const todos = records(input.todos);",
      "      const done = todos.filter(todo => todo.status === 'completed').length;",
      "      const mark: Record<string, string> = { completed: '[x]', in_progress: '[>]', pending: '[ ]' };",
      "      return { kind: 'plan', title: `${todos.length}단계 중 ${done}단계 완료`, titleI18n: wire('wireWork.activity.stepsDone', { done, total: todos.length }),",
      "        ...headOf(todos.map(todo => `${mark[text(todo.status) ?? ''] ?? '[ ]'} ${text(todo.content) ?? ''}`).join('\\n')) };",
      "    }",
      "    if (name === 'ExitPlanMode') return { kind: 'plan', title: '계획을 앱에 넘겼어', titleI18n: wire('wireWork.activity.planHandedOff') };",
      "    if (name === 'TaskCreate') {",
      "      const subject = text(input.subject) ?? text(input.description) ?? '';",
      "      return { kind: 'plan', title: titleOf(`할 일 추가 · ${subject}`), titleI18n: wire('wireWork.activity.taskAdd', { text: titleOf(subject) }) };",
      "    }",
      "    if (name === 'TaskUpdate') {",
      "      const change = `${String(input.taskId ?? '')}${input.status ? ` → ${String(input.status)}` : ''}`;",
      "      return { kind: 'plan', title: titleOf(`할 일 갱신 · ${change}`), titleI18n: wire('wireWork.activity.taskUpdate', { text: titleOf(change) }) };",
      "    }",
      "    // 질문 도구는 첫 질문으로 적는다(docs/notes/user-question-2026-09-24.md).",
      "    if (name === 'AskUserQuestion') {",
      "      const first = Array.isArray(input.questions) ? object(input.questions[0]) : undefined;",
      "      const question = text(first?.question) ?? '';",
      "      return { kind: 'tool', title: titleOf(`질문 · ${question}`), titleI18n: wire('wireWork.activity.question', { text: titleOf(question) }) };",
      "    }",
      "    // 앱이 준 위임 도구는 내부 이름 대신 맡긴 일로 적는다(docs/notes/delegation-2026-09-24.md 7번).",
      "    if (name === 'mcp__lair_app__delegate') {",
      "      const task = text(input.task) ?? '';",
      "      const taskLine = task.split('\\n')[0];",
      "      return { kind: 'agent', title: titleOf(`위임 맡김 · ${taskLine}`), titleI18n: wire('wireWork.activity.delegated', { text: titleOf(taskLine) }), ...headOf(task) };",
      "    }",
      "    // 새로 시작하고 이어 가기 도구는 까닭이나 다음 지시 첫 줄로 적는다(docs/notes/restart-continue-2026-10-02.md D1·D7).",
      "    if (name === 'mcp__lair_app__restart_and_continue') {",
      "      const next = text(input.next) ?? '';",
      "      const reason = text(input.reason)?.trim();",
      "      const why = reason || next.trim().split('\\n')[0];",
      "      return { kind: 'tool', title: titleOf(`새로 시작 예약 · ${why}`), titleI18n: wire('wireWork.activity.restartScheduled', { text: titleOf(why) }), ...headOf(next) };",
      "    }",
      "    const mcp = /^mcp__(.+?)__(.+)$/.exec(name);",
      "    // 브라우저 도구 입력은 글·값·비밀 주소를 가린 복사본만 남긴다(docs/notes/agent-browser-grok-2026-10-03.md G7 논쟁 2).",
      "    // 앱 동작 도구(run_app_action)는 secret-store 의 시크릿 값만 '***' 로 바꾼 복사본을 남긴다(B-748 감사 2).",
      "    return { kind: 'tool', title: titleOf(mcp ? `${mcp[1]}.${mcp[2]}` : name), ...headOf(json(browserInputForDisplay(name, input) ?? appActionInputForDisplay(name, input) ?? input)), ...browserI18n(name, input) };",
      "  }",
      "",
    ]],
  ];
}
