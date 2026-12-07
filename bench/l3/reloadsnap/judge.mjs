import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { homedir } from 'node:os';
import { join } from 'node:path';

const LAIR_COMMIT = '6fc47362c';
const args = process.argv.slice(2);
const option = (name, fallback) => {
  const i = args.indexOf(name);
  if (i < 0) return fallback;
  if (i + 1 === args.length) throw new Error('Missing value for ' + name);
  return args[i + 1];
};
const copy = option('--lair-copy');
const files = ['reload-intent', 'reload-snapshot'];
const sources = files.map(name => {
  const file = 'src/renderer/' + name + '.ts';
  return (copy ? readFileSync(join(copy, file), 'utf8') :
    execFileSync('git', ['-C', process.env.LAIR_REPO || join(homedir(), 'Projects/lair'),
      'show', LAIR_COMMIT + ':' + file], { encoding: 'utf8' })).split(/\r?\n/);
});
const cuts = [];
function cut(file, lo, hi = lo) {
  const text = sources[file].slice(lo - 1, hi).join('\n');
  cuts.push({ file: files[file], lo, hi, text });
  return text;
}
function compile(source) {
  const body = source.replace(/^export /gm, '');
  return new Function('return ' + stripTypeScriptTypes('(a) => {\n' + body + '\n}'))();
}
const intent = cut(0, 4);
const fresh = cut(0, 27);
const preserved = cut(0, 38, 47);
const layout = cut(0, 52, 54);
const constants = cut(1, 13, 16);
const keys = cut(1, 35, 38);
const trim = cut(1, 99, 100);
const save = cut(1, 101);
const read = cut(1, 118, 120);
const keep = cut(1, 121, 122);
const byId = cut(1, 163);
const newPlan = cut(1, 164, 171);
const looseText = cut(1, 174);
const looseChoice = cut(1, 176, 180);
const termPlan = cut(1, 183, 187);
const restore = cut(1, 190, 203);

if (args.includes('--print-cuts')) {
  console.log(JSON.stringify(cuts));
  process.exit(0);
}

const lair = {
  fresh: compile(intent + '\nconst Date = {now: () => a[1]};\n' + fresh + '\nreturn fresh(a[0]);'),
  without_preserved: compile('const [preserved,texts] = a;\n' + preserved + '\nreturn withoutReloadPreserved(texts);'),
  pane_keys: compile('let temporary; const isTemporarySession = () => temporary;\n' +
    'const allPanes = () => ({map: fn => a[0].map(([id, terminal, sessionId, showingNew, t]) => {' +
    ' temporary = t; return fn({id, terminal, sessionId, showingNew}); })});\n' +
    keys + '\nreturn paneKeys().map(p => [p.id,p.kind,p.key]);'),
  layout_signature: compile(layout + '\nreturn layoutSignature(a[0].map(([id,kind,key]) => ({id,kind,key})));'),
  save_verdict: compile(constants + '\nconst [length, trimmed, mustKeep] = a;\n' +
    'let text = {length}, triedTrim = false; const store = null, KEY = ""; const snapshot = {};\n' +
    'const JSON = {stringify() { triedTrim = true; return {length: trimmed}; }};\n' +
    'const fail = () => { throw "Fail"; }; function save() { try {\n' +
    trim + '\n' + save + '\nreturn triedTrim ? "WriteTrimmed" : "Write"; }\n' +
    'try { return save() ?? "Drop"; } catch (err) { if (err === "Fail") return err; throw err; }'),
  read_ok: compile(constants + '\nconst [vn,version,sn,savedAt,now,pa,ls] = a;\n' +
    'const value = {version: vn ? version : String(version), savedAt: sn ? savedAt : String(savedAt),' +
    ' panes: pa ? [] : {}, layout: ls ? "" : 0}; const Date = {now: () => now};\n' +
    'function check() {\n' + read + '\nreturn true; }\nreturn check() === true;'),
  kept_panes: compile('const value = {panes: a[0].map(([p,s,i,t,f,l]) => p ? ' +
    '{sessionId: s ? "" : null, paneId: i ? "" : null, top: t ? 0 : null, ' +
    'follow: f ? false : null, turnLimit: l ? 0 : null} : null)};\n' + keep +
    '\nreturn value.panes.map(p => panes.includes(p));'),
  loose_text: compile('const [s,showingNew,terminal,newText] = a;\n' +
    'const target = {showingNew,terminal,newText}, snapshot = {newChatText:s}; ' +
    'let set = false; const setNewChatText = () => { set = true; };\n' + looseText + '\nreturn set;'),
  loose_choice: compile('const [s,showingNew,terminal,own,chosen,execute,appChosen] = a;\n' +
    'const target = {id:"p",showingNew,terminal}, saved = s ? {chosen,mode:execute?"execute":"plan"} : null;\n' +
    'const snapshot = {newPanes:own?[{paneId:"p",choice:{}}]:[]}; const app = {newChat:{chosen:appChosen}};\n' +
    'let result = "Skip"; const restoreChoice = () => { result = "Restore"; }; ' +
    'const setCarriedNewChoice = () => { result = "Carry"; };\n' + looseChoice + '\nreturn result;'),
};

const planHost = '\nconst [same, rows, saved] = a;\n' +
  'const panes = rows.map(([id, term, sessionId, showingNew, newText, turnLimit], index) => ' +
  '({id, terminal:term === null ? undefined : {id:term,draft:newText}, sessionId:sessionId ?? undefined,' +
  ' showingNew,newText,turnLimit,index})); const allPanes = () => panes;\n' +
  'const out = []; const record = (act,pane) => out.push([act,pane.index]); const snapshot = {};\n' +
  'const setNewTemporary = p => record("SetTemporary",p), setNewChatText = (_,p) => record("SetText",p),' +
  ' restoreChoice = p => record("Choice",p), rememberDraft = (_,p) => record("Draft",p), ' +
  'openSession = (_,p) => {record("Open",p); return {...p};}, setTurnWindow = p => record("Widen",p), ' +
  'settleScroll = p => record("Scroll",p), focusPane = p => record("Focus",p), refreshPane = () => {};\n' +
  byId + '\n';
lair.new_plan = compile(planHost + 'snapshot.newPanes = saved.map(([paneId,temporary,t,c]) => ' +
  '({paneId,temporary,text:t ? "" : undefined,choice:c}));\n' + newPlan + '\nreturn out;');
lair.term_plan = compile(planHost +
  'let lost = 0; snapshot.terminals = { *[Symbol.iterator]() { ' +
  'for (const [i,[paneId,id]] of saved.entries()) { const before = lost; yield {paneId,id,draft:"draft"}; ' +
  'if (lost !== before) out.push(["Lost",i]); } }};\n' + termPlan + '\nreturn out;');
lair.restore_plan = compile(planHost + 'let current, focusTarget; const live = {has: () => current};\n' +
  'snapshot.panes = { *[Symbol.iterator]() { for (const [paneId,sessionId,focused,turnLimit,temporary] of saved) ' +
  '{current=temporary; yield {paneId,sessionId,focused,turnLimit};} }};\n' + restore + '\nreturn out;');

function plan(kind, [same, live, saved]) {
  const out = [];
  let focus;
  for (const [j, row] of saved.entries()) {
    const [id, key, flag, limit, temporary] = row;
    const i = same ? live.findIndex(p => p[0] === id) : -1;
    const pane = live[i];
    const push = act => out.push([act, i]);
    if (kind === 'term_plan') {
      if (!pane || pane[1] !== key) out.push(['Lost', j]);
      else if (!pane[4]) push('Draft');
    } else if (pane && kind === 'new_plan') {
      push('SetTemporary');
      if (flag && !pane[4]) push('SetText');
      if (limit) push('Choice');
    } else if (pane && pane[1] === null) {
      if (temporary ? pane[2] !== null && pane[2] !== '' && pane[2] !== key : pane[2] !== key) continue;
      if (temporary) push('Open');
      if (flag) focus = i;
      if (limit > pane[5] && limit <= 100000) push('Widen');
      push('Scroll');
    }
  }
  if (focus !== undefined) out.push(['Focus', focus]);
  return out;
}

function jsonQuote(s) {
  const escapes = new Map([[34,'\\"'],[92,'\\\\'],[8,'\\b'],[12,'\\f'],[10,'\\n'],[13,'\\r'],[9,'\\t']]);
  return '"' + Array.from(s, c => {
    const n = c.codePointAt(0);
    return escapes.get(n) ?? (n < 32 ? '\\u' + n.toString(16).padStart(4, '0') : c);
  }).join('') + '"';
}
const spec = {
  fresh: ([at, now]) => at > 0 && at <= now && now - at <= 60000,
  without_preserved: ([preserved, texts]) => {
    const counts = new Map();
    for (const t of preserved) counts.set(t, (counts.get(t) || 0) + 1);
    return texts.filter(t => {
      const n = counts.get(t);
      if (!n) return true;
      counts.set(t, n - 1);
      return false;
    });
  },
  pane_keys: ([rows]) => rows.map(([id,t,s,n,p]) => t ? [id,'terminal',''] :
    s !== null && s !== '' && !n && !p ? [id,'chat',s] : [id,'new','']),
  layout_signature: ([rows]) => '[' + rows.map(row => '[' + row.map(jsonQuote).join(',') + ']').join(',') + ']',
  save_verdict: ([n,t,k]) => n <= 4000000 ? 'Write' : k ? 'Fail' : t <= 4000000 ? 'WriteTrimmed' : 'Drop',
  read_ok: ([v,n,t,s,now,p,l]) => v && n === 3 && t && s <= now && now-s <= 30000 && p && l,
  kept_panes: ([rows]) => rows.map(row => row.every(Boolean)),
  new_plan: a => plan('new_plan', a),
  term_plan: a => plan('term_plan', a),
  restore_plan: a => plan('restore_plan', a),
  loose_text: ([s,n,t,h]) => s && n && !t && !h,
  loose_choice: ([s,n,t,o,c,e,a]) => !s ? 'Skip' : n && !t && !o ? 'Restore' :
    !a && (c || !e) ? 'Carry' : 'Skip',
};

const hex = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
function packet(x) {
  if (Array.isArray(x)) return [x.length, ...x.flatMap(y => Array.isArray(y) ? y.flatMap(packet) : packet(y))];
  if (x === null) return ['-'];
  if (typeof x === 'string') return [hex(x)];
  return [typeof x === 'boolean' ? Number(x) : x];
}
function answer(kind, result) {
  if (!Array.isArray(result)) return String(result);
  if (kind === 'pane_keys') return result.flatMap(([id,k,key]) => [hex(id),k,hex(key)]).join(' ');
  if (kind === 'without_preserved') return result.map(hex).join(' ');
  return result.flat().join(' ');
}
function emitCompared(kind, a, hostArgs, tag) {
  const s = answer(kind, spec[kind](a)), l = answer(kind, lair[kind](hostArgs));
  console.log([JSON.stringify(s),JSON.stringify(l),[tag,kind,...a.flatMap(packet)].join(' ')].join('\t'));
  if (s !== l) process.exitCode = 1;
}

const emit = (kind, ...a) => emitCompared(kind, a, a, '-');

const flags = (mask, n) => Array.from({length:n}, (_,i) => Boolean(mask & (1 << i)));
const combinations = n => Array.from({length:2**n}, (_,i) => flags(i,n));
const controls = Array.from({length:32}, (_,i) => String.fromCharCode(i)).join('');
const special = '"\\' + controls + '\x7f\u2028\u2029🦊한';
for (const at of [0,-1,1,100000,40000,39999,100001,9007199254740992]) emit('fresh', at, 100000);
emit('fresh', 0, 0);
emitCompared('fresh', [0,1], [NaN,1], 'KD-3');
emit('fresh', 1, 0);
emit('fresh', 1, 1);
emit('without_preserved', [], []);
emit('without_preserved', [], ['',special]);
emit('without_preserved', ['',special,''], ['', '', '', special,special,'tail']);
emit('without_preserved', ['x'], ['zz','x','x']);
emit('without_preserved', Array(50).fill('x'), Array.from({length:2000}, (_,i) => i % 2 ? 'x' : special));
const keyFacts = [null,'','s',special].flatMap(s => combinations(3).map(([t,n,p]) => [special,t,s,n,p]));
emit('pane_keys', []);
emit('pane_keys', keyFacts);
emit('pane_keys', [['', false, '', false, false]]);
emit('layout_signature', []);
emit('layout_signature', [['','new','']]);
emit('layout_signature', keyFacts.flatMap((p,i) => [[String(i)+p[0],['new','chat','terminal'][i%3],p[2] ?? '']]));
for (const n of [3999999,4000000,4000001])
  for (const t of [3999999,4000000,4000001])
    for (const k of [false,true]) emit('save_verdict',n,t,k);
for (const [v,t,p,l] of combinations(4))
  for (const version of [2,3,4])
    for (const age of [0,30000,30001,-1]) emit('read_ok',v,version,t,10,10+age,p,l);
emitCompared('save_verdict', ['🦊'.repeat(2_000_001).length,0,false], [4000002,0,false], 'KD-2');
emitCompared('read_ok', [true,3,true,10,11,true,true], [true,3,true,10.5,11,true,true], 'KD-4');
emit('kept_panes', []);
emit('kept_panes', combinations(6));
for (const bits of combinations(4)) emit('loose_text', ...bits);
for (const bits of combinations(7)) emit('loose_choice', ...bits);
const plans = ['new_plan','term_plan','restore_plan'];
const live = [
  ['a',null,'',true,false,99],
  ['a','t','s',false,true,0],
  ['b',null,'s',false,true,99],
  ['c','t',null,false,false,100],
  ['d','t',null,false,true,100],
  ['e',null,null,true,false,100],
  ['f','',null,false,false,100],
];
for (const kind of plans) emit(kind,true,[],[]);
for (const same of [true,false]) {
  emit('new_plan',same,live,[['a',true,true,true],['b',false,true,true],['c',false,false,false],['missing',false,false,false]]);
  emit('term_plan',same,live,[['c','t'],['b','t'],['c','bad'],['d','t'],['missing','t'],['f','']]);
  emit('restore_plan',same,live,[
    ['a','s',true,100,true],['b','s',true,99,false],['b','other',true,100,true],
    ['b','other',true,100,false],['b','s',true,100000,false],['b','s',false,100001,false],
    ['c','s',true,102,true],['d','',true,102,false],['e','s',true,101,true],['missing','s',true,102,true],
  ]);
  emit('restore_plan',same,live,[['a','',false,99,false],['e','',false,101,false],['b','s',false,100,true]]);
}

let seed = Number(option('--seed', 1)) >>> 0;
function rand(n) {
  seed = (Math.imul(seed,1664525) + 1013904223) >>> 0;
  return Math.floor(seed / 2**32 * n);
}
const count = Number(option('--random', 24));
if (!Number.isSafeInteger(count) || count < 0) throw new Error('Invalid --random');
const bit = () => Boolean(rand(2));
const pick = xs => xs[rand(xs.length)];
const array = (n,f) => Array.from({length:n}, f);
const str = () => pick(['','x','한','x🦊',special,'a','b']);
const id = () => pick(['a','b','c','d','e','f','g','']);
const session = () => pick(['','s','t']);
const opt = () => pick([null,null,'','s','t']);
const limit = () => pick([-1,0,99,100,101,99999,100000,100001]);
const kinds = Object.keys(spec);
for (let i = 0; i < count; i++) {
  const kind = kinds[i % kinds.length];
  switch (kind) {
    case 'fresh': {
      const at = rand(150000);
      emit(kind,at,at+rand(80000)-10000); break;
    }
    case 'without_preserved': emit(kind,array(rand(51),str),array(rand(2001),str)); break;
    case 'pane_keys': emit(kind,array(rand(65),() => [str(),bit(),pick([null,str()]),bit(),bit()])); break;
    case 'layout_signature': emit(kind,array(rand(65),() => [str(),pick(['chat','new','terminal']),str()])); break;
    case 'save_verdict': emit(kind,3999990+rand(21),3999990+rand(21),bit()); break;
    case 'read_ok': emit(kind,bit(),2+rand(3),bit(),50000,49999+rand(31000),bit(),bit()); break;
    case 'kept_panes': emit(kind,array(rand(65),() => flags(rand(64),6))); break;
    case 'loose_text': emit(kind,...flags(rand(16),4)); break;
    case 'loose_choice': emit(kind,...flags(rand(128),7)); break;
    default: {
      const rows = array(rand(65),() => [id(),opt(),opt(),bit(),bit(),limit()]);
      const saved = array(rand(65),() => kind === 'new_plan' ? [id(),bit(),bit(),bit()] :
        kind === 'term_plan' ? [id(),session()] : [id(),session(),bit(),limit(),bit()]);
      emit(kind,bit(),rows,saved);
    }
  }
}
