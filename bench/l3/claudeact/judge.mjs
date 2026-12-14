import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const [source, accounts, out, count = '3000', seed = '1'] = process.argv.slice(2);
// Reads a pinned file, checks its line count and each judged range (number, sha256 of the lines joined with '\n'),
// and returns the judged lines.
function judged(path, total, ranges) {
  const lines = readFileSync(path, 'utf8').replace(/\r\n/g, '\n').split('\n');
  assert.equal(lines.length, total, path);
  const selected = [];
  for (const [start, end, digest] of ranges) {
    const part = lines.slice(start - 1, end);
    assert.equal(createHash('sha256').update(part.join('\n')).digest('hex'), digest, 'Lair ff223ee4f ' + path + ' lines ' + start + '-' + end);
    selected.push(...part);
  }
  return selected;
}
// src/backend/claude-activity.ts at ff223ee4f.
const RANGES = [
  [12, 13, '1a1d51c5278a329d961ff1d28038b1a69a25825a06a55aaa38ac7f381e284d3d'],
  [15, 16, '7e8c72bc11b7aca22af5b7a01a58f5be537f9e456bf54f95aab8bbf0d9bfce56'],
  [19, 61, 'e6ca193621c0dd24e75b3168ad817102c4fac8d9c4b17c11ad43fdbb9e95f6b4'],
  [64, 110, '7140baeebc9e3e85ad2128c3421c3fcad65b8124f5a4f7c7ade7306565f1d935'],
  [116, 133, 'cfaaf06abedd10dd2b9be538e1b9236cb3638cc0ab8af15a3eccb762f9cd5115'],
  [145, 172, '87f694fc9e5071fcbefdd3c560a595d08bdc36b08009c5722209398af00e0fa2'],
  [191, 195, '7459710a2397edabf8b81ab1773a9822aba77837fff7385fcf848a40515c91a3'],
  [198, 225, '940f9b08cf4e12bc356f1d940c6ed56f9d2b31e7aab06630d7a87152bc6f43c8'],
  [227, 306, 'ab48d46ea5bed56f06230b2b04948b4efcd6684fcbf7bc67805e890e8210b065'],
];
// src/backend/provider-accounts.ts at ff223ee4f: only the key redaction the host runs before the port.
const KEY_RANGES = [
  [15, 16, '38fb5824cdabdd5ade7d7161ae165b4126a81de02e8d5255d1cfbd1c9ef156ab'],
  [27, 27, 'd19d71ae39058f7c754042f4b1fb1170bdeb6841284de1f8f64554008e338fa4'],
  [171, 186, '3c6608c20884164cdbcab9d08027267e7bdd19f0962557f59cb9742c23e569ec'],
  [248, 340, 'd03682c4f3f95ee6be812d7c040f180ecda79fbb1e0b2c259e4b3e28e26a07f2'],
];
const keyOracle = resolve(out + '.keys.ts');
writeFileSync(keyOracle, [
  ...judged(accounts, 694, KEY_RANGES),
  // Host glue: a table lookup without the original's cache, and a way to fill and empty the module sets.
  'const tablesOf = (form: string) => ({ fail: failureTable(form) });',
  'export function setKeys(keys: string[]): void { everKeys.clear(); everKeysEscaped.clear(); for (const k of keys) rememberRedacted(k); }',
].join('\n'));
const K = await import(pathToFileURL(keyOracle).href);
const moduleText = [
  'import { resolve, sep } from "node:path";',
  'import { redactProviderKeys } from ' + JSON.stringify(pathToFileURL(keyOracle).href) + ';',
  'const ACTIVITY_LIMIT = 200;',
  'const wire = (key: string, args?: unknown) => ({key, args});',
  'const shellDelegationMark = () => undefined;',
  'const browserInputForDisplay = () => undefined;',
  'const appActionRunTitle = () => undefined;',
  'const appActionInputForDisplay = () => undefined;',
  ...judged(source, 428, RANGES),
  '  const browserI18n = () => ({});',
  '  return {describe, put, dropped, entries, close: () => { closed = true; }};',
  '}',
  'export {titleOf, titleOfRedacted, commandTitle, headOf, tailOf, patchText, webEventOf, TITLE_LIMIT, DETAIL_LIMIT};',
].join('\n');
const oracle = resolve(out + '.ts');
writeFileSync(oracle, moduleText);
const L = await import(pathToFileURL(oracle).href);
// The port's rules (KD-1) come from the same text with JS syntax edits: ASCII-only `trim()` and `\s`.
let specText = moduleText;
for (const [find, edit, hits] of [[/\.trim\(\)/g, ".replace(/^[\\t-\\r ]+|[\\t-\\r ]+$/g, '')", 0], [/#\+\\s\*/g, '#+[\\t-\\r ]*', 1]]) {
  const found = specText.match(find)?.length ?? 0;
  if (hits) assert.equal(found, hits, String(find)); else assert.ok(found > 0, String(find));
  specText = specText.replace(find, () => edit);
}
const specOracle = resolve(out + '.spec.ts');
writeFileSync(specOracle, specText);
const S = await import(pathToFileURL(specOracle).href);

const rows = [];
// The same rows with the unredacted text as port input, for the run.py mutant `title_before_redact`.
const rawRows = [];
const hex = s => Buffer.from(s, 'utf8').toString('hex') || '-';
const atom = x => typeof x === 'string' ? hex(x) : typeof x === 'boolean' ? Number(x) : x;
const encode = x => Array.isArray(x) ? (x.map(atom).join(',') || '_') : atom(x);
const clean = s => s.replace(/^[\uDC00-\uDFFF]|[\uD800-\uDBFF]$/g, '');
function row(entry, args, native, expected = native, kd = '-', rawArgs = args) {
  assert.notEqual(expected, undefined, entry);
  assert.ok(kd !== '-' || Object.is(encode(expected), encode(native)), entry);
  const line = input => [entry, encode(expected), kd, ...input.map(encode)].join('\t');
  rows.push(line(args));
  rawRows.push(line(rawArgs));
}
const trim = s => s.replace(/^[\t-\r ]+|[\t-\r ]+$/g, '');
const first = s => s.split('\n')[0];
// The port takes the text the host has already redacted; Lair's own answers start from the raw text.
function textCase(s) {
  const r = K.redactProviderKeys(s);
  const t = L.titleOf(s);
  const v = S.titleOfRedacted(r).replace(/[\uD800-\uDBFF]…$/, '…');
  const splitPair = /[\uD800-\uDBFF]…$/.test(t);
  const kd = t === v ? '-' : splitPair && t.replace(/[\uD800-\uDBFF]…$/, '…') === v ? 'KD-2' : 'KD-1';
  row('title_range', [r], t, v, kd, [s]);
  const lair = L.commandTitle(s);
  assert.equal(lair.title, t);
  const cut = S.commandTitle(r).titleCut;
  row('command_title', [r], [t, lair.titleCut], [v, cut], cut === lair.titleCut ? kd : 'KD-1', [s]);
  for (const [entry, value, input] of [['head_len', L.headOf(s), r], ['tail_start', L.tailOf(s), s]]) {
    const native = value.detail ?? '';
    const expected = clean(native);
    row(entry, [input], native, expected, native === expected ? '-' : 'KD-2', [s]);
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


// Fixed cases with registered account keys. Everything above ran with an empty key set (redaction is the identity).
const keyless = rows.length;
const KEY = 'sk-test-0123456789abcdefghij';
const QUOTED = 'pw-"quoted"\\0123456789';
assert.equal(K.redactProviderKeys('run ' + KEY), 'run ' + KEY);
textCase('run ' + KEY);
K.setKeys([KEY, QUOTED]);
const redacted = (s, want) => { assert.equal(K.redactProviderKeys(s), want); textCase(s); };
// A key inside the first line, a whole-text key (headOf of a non-empty raw stays non-empty) and the empty raw.
redacted('export TOKEN=' + KEY + ' && run', 'export TOKEN=<redacted> && run');
redacted(KEY, '<redacted>');
assert.equal(L.headOf(KEY).detail, '<redacted>');
redacted('', '');
assert.deepEqual(L.headOf(''), {});
// A key straddling the 300-unit title cut and the 2 000-unit head cut: no key prefix survives.
for (const at of [271, 280, 290, 299, 300]) {
  const s = 'x'.repeat(at) + KEY + ' tail';
  textCase(s);
  assert.ok(!L.titleOf(s).includes('sk-'));
}
// Over the limit only before redaction: the title is not cut.
assert.equal(L.commandTitle('x'.repeat(280) + KEY).titleCut, false);
textCase('x'.repeat(280) + KEY);
for (const at of [1971, 1990, 1999, 2000]) {
  const s = 'x'.repeat(at) + KEY + ' tail';
  textCase(s);
  assert.ok(!L.headOf(s).detail.includes('sk-'));
}
// A key on line 2 only: cut, and the title is unchanged.
assert.deepEqual(L.commandTitle('title\n' + KEY), {title:'title', titleCut:true});
textCase('title\n' + KEY);
textCase('# **' + KEY + '**\r\n' + KEY);
// The JSON-escaped form of a key differs from the key.
redacted(JSON.stringify({password:QUOTED}), '{"password":"<redacted>"}');
redacted(QUOTED, '<redacted>');
textCase('x'.repeat(290) + JSON.stringify(QUOTED));
textCase(KEY + KEY + ' 한 ' + KEY);
// A Read target, a shell command and the command-mode delegation title.
for (const [name, input, value] of [['Read', {file_path:'/tmp/' + KEY + '.txt'}, '/tmp/' + KEY + '.txt'],
  ['Bash', {command:'curl -H ' + KEY + '\nnext'}, 'curl -H ' + KEY + '\nnext']]) {
  const a = act.describe(name, input);
  assert.deepEqual({title:a.title, titleCut:a.titleCut}, L.commandTitle(value));
  assert.ok(!a.title.includes('sk-'));
  textCase(value);
}
delegateCommand('use ' + KEY, 'cmd');
delegateCommand(undefined, 'echo ' + KEY + '\nnext');
K.setKeys([]);

writeFileSync(out, rows.join('\n')+'\n');
writeFileSync(out + '.raw', rawRows.join('\n')+'\n');
console.log(rows.length + ' cases from Lair ff223ee4f (' + (rows.length - generated) + ' fixed, of which ' + (rows.length - keyless) + ' with registered keys)');
