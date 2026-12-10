import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const [source, out, count = '3000', seed = '1'] = process.argv.slice(2);
const lines = readFileSync(source, 'utf8').replace(/\r\n/g, '\n').split('\n');
assert.equal(lines.length, 419);
// The judged line ranges of Lair dc75b4738 and the sha256 of each (lines joined with '\n').
const RANGES = [
  [11, 12, '1a1d51c5278a329d961ff1d28038b1a69a25825a06a55aaa38ac7f381e284d3d'],
  [14, 15, '7e8c72bc11b7aca22af5b7a01a58f5be537f9e456bf54f95aab8bbf0d9bfce56'],
  [18, 54, '53899e67f24cfbaa3307075075e0da1d0aa5afe8ac7881ddcfd4c173056425cc'],
  [57, 101, '5e1373a987c3eac7d6d920e229ed66ab75678e7ec4588ed7ec756b341bef4444'],
  [107, 124, 'cfaaf06abedd10dd2b9be538e1b9236cb3638cc0ab8af15a3eccb762f9cd5115'],
  [136, 163, '87f694fc9e5071fcbefdd3c560a595d08bdc36b08009c5722209398af00e0fa2'],
  [182, 186, '7459710a2397edabf8b81ab1773a9822aba77837fff7385fcf848a40515c91a3'],
  [189, 216, '940f9b08cf4e12bc356f1d940c6ed56f9d2b31e7aab06630d7a87152bc6f43c8'],
  [218, 297, '60d7d1ab42116cb2d70f72b2ff6c284b1904850e482104ddc450a737f11c83b7'],
];
const selected = [];
for (const [start, end, digest] of RANGES) {
  const part = lines.slice(start - 1, end);
  assert.equal(createHash('sha256').update(part.join('\n')).digest('hex'), digest, 'Lair dc75b4738 lines ' + start + '-' + end);
  selected.push(...part);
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
// A command-mode delegation is titled by the first line of its description, else of its command.
function delegateCommand(description, command) {
  const a = act.describe('mcp__lair_app__delegate', {mode:'command', description, command});
  const label = ((description?.trim() || command?.trim() || '').split('\n')[0] ?? '').trim();
  assert.equal(a.titleI18n.key, 'wireWork.activity.delegatedCommand');
  assert.equal(a.titleI18n.args.text, L.titleOf(label));
  textCase(label);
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
  row('put_action', [closed,known,dropped,size,droppedSize], code);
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

// Fixed cases (LMAPWXWY-T1): each special text in every text input. A lone surrogate does not survive the
// UTF-8 wire, so it stays host-side.
const generated = rows.length;
const specials = [...Array.from({length:32}, (_, i) => String.fromCharCode(i)), '"', '\\', '\u2028', '\u2029', '\uFEFF'];
for (const s of ['', ...specials.flatMap(c => [c, 'a' + c + 'b'])]) {
  textCase(s);
  files(s);
  why(s, 'next');
  why('', s);
  delegateCommand(s, 'cmd');
  pathCase(s);
  pathCase(s + '.png');
  result([{text:s}, {type:s}]);
  todo([{status:'completed', content:s}, {status:s, content:'x'}]);
  patch([{oldStart:s, oldLines:s, newStart:s, newLines:s, lines:[s, '+' + s, '-' + s]}]);
  web('WebFetch', {url:'u'}, {is_error:true, content:'Error: ' + s}, undefined);
  web('WebFetch', {url:s}, {}, {code:500, codeText:s, url:s});
  web('WebSearch', {query:s}, {}, {results:[]});
}
for (const name of names) for (const c of specials) { tool(c + name); tool(name + c); }
patch([]);
patch([{oldStart:1}]);
patch([{lines:[]}, {lines:[]}]);
result([{}, {}]);
result([]);
todo([]);
for (const [description, command] of [['desc', 'cmd'], [' two\nlines ', 'cmd'], ['', ' first\nsecond'], ['  ', 'only command'],
  [undefined, 'c\r\nd'], ['', ''], [undefined, undefined], ['# **bold**', 'cmd'], ['x'.repeat(301), 'cmd']]) delegateCommand(description, command);

writeFileSync(out, rows.join('\n')+'\n');
console.log(rows.length + ' cases from Lair dc75b4738 (' + (rows.length - generated) + ' fixed)');
