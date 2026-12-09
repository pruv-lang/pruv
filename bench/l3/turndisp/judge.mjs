// LMAP-XH judge: Lair dc75b4738 src/logic/narration.ts `turnDisplay` / `displayText` / `foldsAsProgress`, run as Lair.
// The pinned files are read with `git show` (or from --lair-copy DIR holding the same paths). reply-blocks.ts has its three import
// lines swapped for the exact source lines they import (as bench/l3/replyblocks/run.py does); narration.ts imports that copy.
// The spec lane is the same text with the port rules: KD-1 ASCII `\s` / trim / trimEnd, KD-2 a 200-unit report cut before a split
// surrogate pair. Each edit is counted. Output rows: spec<TAB>lair<TAB>tag packet, packet = "<growing> <at> <Turn fields>".
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import { join, dirname } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { parseArgs } from 'node:util';

const {values, positionals: [copy]} = parseArgs({
  allowPositionals: true,
  options: {seed: {type: 'string', default: '1'}, random: {type: 'string', default: '3000'}, 'print-cells': {type: 'boolean'}},
});
const HERE = dirname(fileURLToPath(import.meta.url));
const PIN = 'dc75b4738';
const REPO = process.env.LAIR_REPO || join(homedir(), 'Projects/lair');
const source = path => copy ? readFileSync(join(copy, path), 'utf8')
  : execFileSync('git', ['-C', REPO, 'show', `${PIN}:${path}`], {encoding: 'utf8', maxBuffer: 1 << 26});

function need(cond, what) { if (!cond) throw new Error('pinned source changed: ' + what); }
function edit(s, old, now, count) {
  const parts = s.split(old);
  need(parts.length - 1 === count, `${old} x${parts.length - 1}, want ${count}`);
  return parts.join(now);
}
const ASPACE = '[\\t\\n\\v\\f\\r ]';
const TRIM = ".replace(/^[\\t\\n\\v\\f\\r ]+|[\\t\\n\\v\\f\\r ]+$/g, '')";

async function oracle() {
  const lines = source('src/logic/reply-blocks.ts').split('\n');
  need(lines[3].startsWith('import type { AgentReport }') && lines[4].includes('hasCandidatePrefix') && lines[5].includes('REPORT_HEADINGS'), 'imports');
  const shared = source('src/shared/reply-blocks.ts').split('\n');
  const memory = source('src/shared/common-memory.ts').split('\n');
  const fixed = [];
  for (const n of [5, 6, 9, 12, 13, 14, 15]) fixed.push(shared[n - 1]);
  need(fixed[0].startsWith('export const NEXT_DELIM') && fixed[2].startsWith('export const MEMORY_DELIM') && fixed[6] === '};', 'shared/reply-blocks.ts');
  for (const n of [72, 75, 76, 77]) fixed.push(memory[n - 1]);
  need(fixed[7].startsWith('export const CANDIDATE_LINE') && fixed[10] === '}', 'common-memory.ts');
  const blocks = [...lines.slice(0, 3), ...fixed, ...lines.slice(6)].join('\n');
  const narr = edit(source('src/logic/narration.ts'), "from './reply-blocks.js'", "from './blocks.ts'", 1);

  let sb = edit(blocks, '[^\\\\w\\\\s<`]', '[^\\\\w\\\\t\\\\n\\\\v\\\\f\\\\r <`]', 1);
  sb = edit(sb, '\\\\s', ASPACE.replaceAll('\\', '\\\\'), 9);
  const literal = sb.match(/(?<!\\)\\s/g).length;
  need(literal === 21, `regex literal \\s x${literal}`);
  sb = sb.replace(/(?<!\\)\\s/g, () => ASPACE);
  sb = edit(sb, '.trim()', TRIM, 9);
  sb = edit(sb, '.trimEnd()', ".replace(/[\\t\\n\\v\\f\\r ]+$/, '')", 3);
  sb = edit(sb, 'content.slice(0, 200)', 'content.slice(0, /[\\uD800-\\uDBFF]/.test(content[199]) ? 199 : 200)', 1);
  let sn = edit(narr, '\\s', ASPACE, 2);
  sn = edit(sn, '.trim()', TRIM, 19);
  sn = edit(sn, "from './blocks.ts'", "from './spec_blocks.ts'", 1);

  const work = mkdtempSync(join(tmpdir(), 'turndisp-lair-'));
  try {
    for (const [f, s] of [['blocks.ts', blocks], ['narr.ts', narr], ['spec_blocks.ts', sb], ['spec_narr.ts', sn]]) writeFileSync(join(work, f), s);
    return [await import(pathToFileURL(join(work, 'narr.ts')).href), await import(pathToFileURL(join(work, 'spec_narr.ts')).href)];
  } finally {
    rmSync(work, {recursive: true, force: true});
  }
}
const [LAIR, SPEC] = await oracle();

// ---- the packet: encoded from the declarations of root.pruv ----
const decl = readFileSync(join(HERE, 'root.pruv'), 'utf8').replace(/\/\/[^\n]*/g, '');
const STRUCTS = {};
for (const m of decl.matchAll(/^pub struct (\w+) \{([^}]*)\}/gm))
  STRUCTS[m[1]] = m[2].split(',').map(s => s.trim()).filter(Boolean).map(s => s.split(':').map(x => x.trim()));
const T = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
function enc(type, v, out) {
  let m;
  if ((m = type.match(/^Option<(.*)>$/))) { if (v === undefined) out.push('-'); else { out.push('+'); enc(m[1], v, out); } }
  else if ((m = type.match(/^Vec<(.*)>$/))) { out.push(String(v.length)); for (const x of v) enc(m[1], x, out); }
  else if (type === 'String') out.push(T(v));
  else if (type === 'bool') out.push(v ? '1' : '0');
  else if (STRUCTS[type]) for (const [name, t] of STRUCTS[type]) enc(t, v[name], out);
  else out.push(v);
}

// ---- host model -> Lair objects ----
const STATUS = {Running: 'running', WaitingApproval: 'waiting-approval', Stopping: 'stopping', Completed: 'completed', Failed: 'failed', Interrupted: 'interrupted', Unknown: 'unknown'};
const KIND = {Note: 'note', Reasoning: 'reasoning', Plan: 'plan', Command: 'command', FileChange: 'file-change', Tool: 'tool', WebSearch: 'web-search', Image: 'image', Agent: 'agent', Notice: 'notice'};
const AKIND = {Question: 'question', Elicitation: 'elicitation', OtherKind: 'command'};
function turnOf(t) {
  return {
    rules: {app: {narration: t.narration}}, reply: t.reply, status: STATUS[t.status],
    activity: t.activity.map(a => ({id: a.id, kind: KIND[a.kind], title: a.title, detail: a.detail, truncated: a.truncated,
      progressOnly: a.progress_only, noteId: a.note_id, asksUser: a.asks_user, status: 'completed', startedAt: ''})),
    approvals: t.approvals.map(p => ({itemId: p.item_id, kind: AKIND[p.kind]})),
  };
}
const hx = s => Buffer.from(s.toWellFormed(), 'utf8').toString('hex');
const optx = s => s === undefined ? '-' : '+' + hx(s);
function answer(mod, c) {
  const turn = turnOf(c.turn);
  const v = mod.turnDisplay(turn, c.growing);
  const note = turn.activity[c.at];
  const folds = note ? mod.foldsAsProgress(turn, note) : false;
  return `B${hx(v.body)} N${v.notes.map(n => `${hx(n.id)},${hx(n.text)},${n.truncated ? 1 : 0};`).join('')} L${optx(v.live)} A${optx(v.last)} P${v.replyProgress.map(p => hx(p) + ',').join('')} D${hx(mod.displayText(v))} F${folds ? 1 : 0}`;
}

// ---- cases ----
let seed = Number(values.seed) >>> 0 || 1;
function rnd(n) { seed ^= seed << 13; seed >>>= 0; seed ^= seed >>> 17; seed ^= seed << 5; seed >>>= 0; return seed % n; }
const pick = list => list[rnd(list.length)];
const chance = p => rnd(100) < p;

const act = (o = {}) => ({id: 'a', kind: 'Note', title: '', detail: undefined, truncated: false, progress_only: false, note_id: undefined, asks_user: undefined, ...o});
const note = (id, detail, o = {}) => act({id, kind: 'Note', title: 'note', detail, ...o});
const tool = (id, o = {}) => act({id, kind: 'Tool', title: 'ls', ...o});
const turn = (o = {}) => ({narration: true, reply: undefined, status: 'Completed', activity: [], approvals: [], ...o});

const fixed = [];
const add = (t, growing, at = 0, tag = '-') => fixed.push({turn: t, growing, at, tag});
const both = (t, at = 0) => { add(t, false, at); add(t, true, at); };
const SPECIAL = [...Array.from({length: 32}, (_, i) => String.fromCharCode(i)), '"', '\\', ' ', ' ', ' ', '　'];
for (const ch of SPECIAL) {
  // every text field with each special character, alone and around text
  for (const s of [ch, `${ch}x${ch}`, `a\n${ch}\nb`]) {
    both(turn({reply: s, activity: [note('n', s), tool('t')]}));
    both(turn({reply: 'r', activity: [note(s, 'x', {note_id: s}), tool(s, {title: s, note_id: s})], approvals: [{item_id: s, kind: 'Question'}]}));
    both(turn({reply: '', activity: [act({id: 'n', title: s}), tool('t')]}));
  }
}
const fixedSpecial = fixed.length;
for (const narration of [false, true]) for (const status of Object.keys(STATUS)) both(turn({narration, status, reply: 'hi', activity: [note('n', 'hi'), tool('t')]}));
both(turn());
both(turn({narration: false}));
both(turn({reply: '', activity: [act()], approvals: []}));
both(turn({activity: [act({truncated: true, progress_only: true, asks_user: true})]}));
for (const detail of ['', undefined]) both(turn({reply: 'title text', activity: [act({id: 'n', title: 'title text', detail}), tool('t')]}));
both(turn({activity: [note('', 'x'), tool('t', {note_id: ''}), tool('u')]}));
both(turn({activity: [note('', 'x'), tool('t', {note_id: 'other'})]}));
both(turn({activity: [note('n', 'x'), tool('t', {note_id: 'other'})]}));
both(turn({activity: [note('n', 'x'), tool('t', {note_id: 'n', asks_user: false}), tool('u', {asks_user: true})]}));
both(turn({activity: [note('n', 'x'), tool('t', {note_id: 'n', asks_user: true}), tool('u')]}));
both(turn({activity: [note('n', 'x'), act({id: 'r', kind: 'Reasoning'}), act({id: 's', kind: 'Notice'})]}));
both(turn({activity: [note('n', 'x'), note('m', 'y'), tool('t')]}), 1);
both(turn({activity: [note('n', 'x'), tool('t'), note('n', 'y', {progress_only: true})]}));
both(turn({activity: [note('n', 'x')]}), 5);
// length and line limits, with a surrogate pair at the edge
for (const n of [398, 399, 400, 401]) for (const tail of ['', '\u{1F600}', '한']) both(turn({reply: 'a'.repeat(n) + tail, status: 'Running', activity: [note('n', 'a'.repeat(n) + tail), tool('t')]}));
for (const n of [1, 3, 4, 5, 6]) { const s = Array.from({length: n}, (_, i) => 'l' + i).join('\n'); both(turn({reply: s, status: 'Running', activity: [note('n', s), tool('t')]})); both(turn({reply: '', activity: [note('n', `\n\n${s}\n\n`), tool('t')]})); }
const TITLES = ['질문 ·', '질문 · ', '질문 · 뭐', '질문 ·x', '새로 시작 예약 ·', '새로 시작 예약 · a', '새로 시작 예약 ·a', '질문 준비 중', '새로 시작 예약 준비 중', '질문 준비 중 ', ' 질문 ·', '계획을 앱에 넘겼어', '계획 넘김 준비 중', '계획 넘김 준비 중!', '질문', ''];
for (const title of TITLES) for (const kind of ['Tool', 'Plan']) for (const asks_user of [undefined, false, true])
  add(turn({reply: 'x', status: 'Running', activity: [note('n', 'x'), tool('t', {title, kind, asks_user})]}), true);
for (const kind of Object.keys(AKIND)) for (const item_id of ['t', 'z']) add(turn({activity: [note('n', 'x'), tool('t', {asks_user: false})], approvals: [{item_id, kind}]}), false);
// chip blocks with blank lines between bullets (the updated chipBlock)
for (const bullet of ['- ', '• ', '1. ', '2) ', '']) for (let chips = 1; chips <= 4; chips++) for (const gap of ['\n\n', '\n', '\n\n\n']) for (const after of ['', '\n\ntail text', '\n\n- next', '\n<br>\n\n- last', '\n\nplain\n- x']) {
  const s = 'body\n<<<LAIR_NEXT>>>\n' + Array.from({length: chips}, (_, i) => `${bullet}chip ${i}`).join(gap) + after;
  add(turn({reply: 'r', activity: [note('n', s)]}), false);
}
for (const s of ['<<<LAIR_NEXT>>>\n- a\n\n- a\n\n- a\n\n- b\n\nrest', '<<<LAIR_NEXT>>>\n\n- a\n\n<br>\n- b', '<<<LAIR_NEXT>>>\n- <br>a\n\n<br>\n\n- b', '<<<LAIR_NEXT>>>\n- a\n\n- ' + 'z'.repeat(61) + '\n\n- b'])
  add(turn({reply: 'r', activity: [note('n', 'x\n' + s)]}), false);
// progress lines: reply tail, last note, progress-only first line
for (const s of ['› a', 'x\n› a', '› a\nx', '› a\n› b', '›', 'x\n›', '```\n› a\n```', 'done. › next', '  › indented', '› ', '\n\n› only\n\n']) {
  both(turn({reply: s}));
  both(turn({reply: s, status: 'Failed', activity: [note('n', s)]}));
  both(turn({reply: '', activity: [note('n', s, {progress_only: true})]}));
  both(turn({reply: '', activity: [note('n', s), tool('t')]}));
}
// a repeated note id: the later note counts as folded through the earlier one, and its text is cut by a delimiter in the reply
for (const status of ['Failed', 'Completed']) {
  const s = '› a\nb\n<<<LAIR_NEXT>>>\n› c';
  both(turn({reply: s, status, activity: [note('n', 'x'), tool('t'), note('n', s)]}));
}
for (const s of ['\n\n  › marked\nplain', '› \n \nsecond', ' \n\n', 'one\ntwo']) { both(turn({activity: [note('n', s, {progress_only: true})]})); both(turn({activity: [note('n', s), tool('t')]})); }

const LINES = ['', ' ', 'hello', '진행 상황이야', '› 읽는 중', '› ', '›', 'ok. › next step', '```', '~~~', '| a | b |', '|---|---|', '- item', '1. one', '> quote', '  indented', '\t› tab',
  '<<<LAIR_NEXT>>>', '<<<LAIR_REPORT>>>', '<<<LAIR_MEMORY>>>', '<<<LAIR', '- chip', '• chip two', 'Verified: yes', '- more', 'global: x', '<br>', '<plan>', '</plan>', '<proposed_plan>', '</proposed_plan>',
  '"quoted"', '\u{1F600} emoji', ' ', '　x　', 'a'.repeat(120), '긴'.repeat(210), 'x\r', '\x00', '# head'];
function text(max = 6) {
  const n = rnd(max);
  const lines = Array.from({length: n}, () => pick(LINES));
  let s = lines.join(chance(15) ? '\r\n' : '\n');
  if (chance(15)) s = pick([' ', '\n', '\t']) + s;
  if (chance(15)) s += pick([' ', '\n', '\n\n']);
  if (chance(3)) s = pick(['a', '한', '\u{1F600}']).repeat(190 + rnd(220));
  return s;
}
const IDS = ['', 'n1', 'n2', 'n3', 't1', 't2'];
function random() {
  const activity = [];
  const texts = [];
  for (let i = 0, n = rnd(9); i < n; i++) {
    if (chance(45)) {
      const detail = chance(75) ? (chance(50) ? text(3) : pick(['x', 'doing it', '› p', 'a\nb', ''])) : undefined;
      const title = chance(60) ? text(3) : 'note';
      texts.push(detail || title);
      activity.push(act({id: pick(IDS), title, detail, truncated: chance(10), progress_only: chance(15)}));
    } else {
      activity.push(act({id: pick(IDS), kind: pick(Object.keys(KIND).slice(1)), title: chance(25) ? pick(TITLES) : 'run', note_id: chance(50) ? pick(IDS) : undefined,
        asks_user: chance(70) ? undefined : chance(30)}));
    }
  }
  let reply = chance(8) ? undefined : text(8);
  if (texts.length && chance(40)) reply = chance(70) ? texts.at(-1) : pick(texts);
  if (reply !== undefined && chance(10)) reply = ` ${reply}\n`;
  const approvals = Array.from({length: chance(20) ? rnd(3) + 1 : 0}, () => ({item_id: pick(IDS), kind: pick(Object.keys(AKIND))}));
  const t = {narration: chance(90), reply, status: chance(55) ? 'Completed' : pick(Object.keys(STATUS)), activity, approvals};
  const notes = activity.flatMap((a, i) => a.kind === 'Note' ? [i] : []);
  return {turn: t, growing: chance(45), at: notes.length && chance(90) ? pick(notes) : rnd(10), tag: '-'};
}

function line(c) {
  const out = [c.growing ? '1' : '0', String(c.at)];
  enc('Turn', c.turn, out);
  return `${JSON.stringify(answer(SPEC, c))}\t${JSON.stringify(answer(LAIR, c))}\t${c.tag} ${out.join(' ')}`;
}

// ---- perf cells ----
function cells() {
  const reply = n => Array.from({length: n}, (_, i) => i % 5 === 4 ? `› step ${i} is running now` : `line ${i}: some answer text here`).join('\n');
  const chips = '\n<<<LAIR_NEXT>>>\n- first chip\n\n- second chip';
  const activity = (total, notes) => {
    const out = [];
    const every = Math.floor(total / notes);
    for (let i = 0; i < total; i++) {
      const k = Math.floor(i / every);
      if (i % every === 0 && k < notes) out.push(note('n' + k, k % 2 === 0 ? `checking part ${k} of the change` : reply(6)));
      else out.push(tool('t' + i, {note_id: 'n' + Math.min(k, notes - 1), title: 'run the tests'}));
    }
    return out;
  };
  const s = {turn: turn({narration: false, reply: 'one line of the answer\nsecond line\nthird line'}), growing: false, at: 0, tag: '-'};
  const m = {turn: turn({reply: reply(20) + chips, activity: activity(20, 4)}), growing: false, at: 0, tag: '-'};
  const l = {turn: turn({reply: reply(400), activity: activity(300, 60)}), growing: false, at: 0, tag: '-'};
  const d = {turn: turn({reply: reply(20), activity: Array.from({length: 5}, (_, i) => note('n' + i, reply(6)))}), growing: false, at: 0, tag: '-'};
  return [s, m, l, d];
}

if (values['print-cells']) {
  process.stdout.write(cells().map(line).join('\n') + '\n');
} else {
  const all = [...fixed, ...cells()];
  for (let i = 0; i < Number(values.random); i++) all.push(random());
  process.stdout.write(all.map(line).join('\n') + '\n');
  process.stderr.write(`${fixed.length} fixed (${fixedSpecial} special-character), 4 perf inputs, ${values.random} random, seed ${values.seed}`);
}
