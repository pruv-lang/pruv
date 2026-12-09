// LMAP-XI judge: Lair dc75b4738 src/shared/async-reply.ts `parseAsyncReply` / `asyncReplyDisplay`, run as Lair.
// The pinned files are read with `git show` (or from --lair-copy DIR holding the same paths). The module is built from the
// exact source lines: async-reply.ts 6-8 and 41-96, i18n/core.ts `fill`, and the two asyncQuestion.answerLine messages.
// The spec lane is the same text with the port rules: KD-1 the tape reader limits (nesting 128, 16 MiB), KD-3 an index read
// exactly from the number token up to 2^53 - 1. KD-2 (lone surrogates become U+FFFD) is the UTF-8 encoding of both answers.
// Output rows: spec<TAB>lair<TAB>tag packet, packet = "<lang 0 ko / 1 en> x<hex text>".
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { parseArgs } from 'node:util';

const {values, positionals: [copy]} = parseArgs({
  allowPositionals: true,
  options: {seed: {type: 'string', default: '1'}, random: {type: 'string', default: '3000'}, 'print-cells': {type: 'boolean'}},
});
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

const HELPERS = `
function limited(s: string): unknown {
  const value = JSON.parse(s);
  let depth = 0, inString = false;
  for (let i = 0; i < s.length; i++) {
    const c = s[i];
    if (inString) { if (c === '\\\\') i++; else if (c === '"') inString = false; }
    else if (c === '"') inString = true;
    else if (c === '[' || c === '{') { if (++depth > 128) throw new Error('depth'); }
    else if (c === ']' || c === '}') depth--;
  }
  if (Buffer.byteLength(s) > 16777216) throw new Error('size');
  return value;
}
function exactIndex(text: string): boolean {
  const m = text.match(/(-?)(\\d+)(?:\\.(\\d+))?(?:[eE]([+-]?\\d+))?[\\t\\n\\r ]*\\][\\t\\n\\r ]*$/);
  if (!m) return false;
  const digits = m[2] + (m[3] ?? '');
  if (/^0+$/.test(digits)) return true;
  if (m[1]) return false;
  const point = m[2].length + Number(m[4] ?? 0);
  if (point <= 0 || point - digits.length > 40) return false;
  if (point < digits.length && !/^0*$/.test(digits.slice(point))) return false;
  const value = point < digits.length ? BigInt(digits.slice(0, point)) : BigInt(digits) * 10n ** BigInt(point - digits.length);
  return value <= 9007199254740991n;
}
`;

async function oracle() {
  const lines = source('src/shared/async-reply.ts').split('\n');
  need(lines[5].startsWith('const OPEN =') && lines[7].startsWith('const ITEM_KIND ='), 'constants');
  need(lines[41].startsWith('export function parseAsyncReply') && lines[75].startsWith('function answerLines') && lines[83].startsWith('export function asyncReplyDisplay') && lines[95] === '}', 'functions');
  const core = source('src/shared/i18n/core.ts').split('\n');
  need(core[97].startsWith('function fill(') && core[100] === '}', 'fill');
  const messages = source('src/shared/i18n/async-question.ts').split('\n');
  need(messages[12].includes("'asyncQuestion.answerLine'") && messages[32].includes("'asyncQuestion.answerLine'"), 'messages');
  const text = [
    `const MESSAGES: any = {ko: {${messages[12]}}, en: {${messages[32]}}};`,
    ...core.slice(97, 101),
    'const asyncText = { in: (language: string, key: string, params: Record<string, unknown>) => fill(MESSAGES[language][key], params) };',
    "const uiLanguage = () => 'ko';",
    ...lines.slice(5, 8), ...lines.slice(40, 96),
  ].join('\n') + '\n';
  let spec = edit(text, 'JSON.parse(body.slice(OPEN.length, body.length - CLOSE.length).trim())', 'limited(body.slice(OPEN.length, body.length - CLOSE.length).trim())', 1);
  spec = edit(spec, 'JSON.parse(questionItemId)', 'limited(questionItemId)', 1);
  spec = edit(spec, 'Number.isInteger(id[2]) && id[2] >= 0', "typeof id[2] === 'number' && exactIndex(questionItemId)", 1) + HELPERS;
  const work = mkdtempSync(join(tmpdir(), 'asyncdisp-lair-'));
  try {
    writeFileSync(join(work, 'lair.ts'), text);
    writeFileSync(join(work, 'spec.ts'), spec);
    return [await import(pathToFileURL(join(work, 'lair.ts')).href), await import(pathToFileURL(join(work, 'spec.ts')).href)];
  } finally {
    rmSync(work, {recursive: true, force: true});
  }
}
const [LAIR, SPEC] = await oracle();

const hx = s => Buffer.from(s.toWellFormed(), 'utf8').toString('hex');
function answer(mod, c) {
  const rows = mod.parseAsyncReply(c.text);
  const r = rows === null ? '-' : rows.map(x => `${hx(x.question)},${hx(x.answer)},${x.itemId === undefined ? '-' : '+' + hx(x.itemId)},${x.index === undefined ? '-' : String(x.index)};`).join('');
  return `D${hx(mod.asyncReplyDisplay(c.text, c.en ? 'en' : 'ko'))} R${r}`;
}

// ---- cases ----
let seed = Number(values.seed) >>> 0 || 1;
function rnd(n) { seed ^= seed << 13; seed >>>= 0; seed ^= seed >>> 17; seed ^= seed << 5; seed >>>= 0; return seed % n; }
const pick = list => list[rnd(list.length)];
const chance = p => rnd(100) < p;

const OPEN = '<send_user_message_question_reply>';
const CLOSE = '</send_user_message_question_reply>';
const KIND = 'request_user_input_async';
const block = (json, sep = '\n') => OPEN + sep + json + sep + CLOSE;
const S = JSON.stringify;
const id = (item, index) => S([KIND, item, index]);
const row = (o = {}) => ({answer: 'yes', question: 'go?', questionItemId: id('item-1', 0), ...o});
const reply = (...rows) => block(S(rows));

const fixed = [];
const add = (text, en = false) => fixed.push({text, en});
const both = text => { add(text, false); add(text, true); };

const SPECIAL = [...Array.from({length: 32}, (_, i) => String.fromCharCode(i)), '"', '\\', ' ', ' '];
const uesc = ch => '\\u' + ch.charCodeAt(0).toString(16).padStart(4, '0');
for (const ch of SPECIAL) {
  for (const s of [ch, `${ch}x${ch}`]) {
    // every text field, escaped by JSON.stringify
    both(reply(row({question: s})));
    add(reply(row({answer: s})));
    add(reply(row({questionItemId: id(s, 1)})));
    add(reply(row({questionItemId: s})));
    add(reply(row({[s]: 'k'})));
    // raw inside the JSON text (a raw control makes JSON.parse fail)
    add(block(`[{"answer":"${s}","question":"q"}]`));
    add(block(`[{"answer":"a","question":"${s}"}]`));
    add(block(`[{"answer":"a","question":"q","questionItemId":"${s}"}]`));
    // around the block
    both(`${s}\n\n${reply(row())}\n\n${s}`);
    add(s + reply(row()) + s);
    add(s);
  }
  add(block(`[{"answer":"${uesc(ch)}","question":"x${uesc(ch)}y","questionItemId":"${uesc(ch)}"}]`));
  add(block(`[{"${uesc(ch)}":1,"answer":"a","question":"q"}]`));
}
const fixedSpecial = fixed.length;

both('');
both('plain text');
both('<');
both(OPEN);
both(CLOSE);
both(OPEN + CLOSE);
both(OPEN + ' \n ' + CLOSE);
both(OPEN + CLOSE + OPEN);
for (const json of ['[]', '{}', 'null', '0', '""', 'false', 'true', '[[]]', '[{}]', '[null]', '[0]', '[""]', '[false]', '[[{"answer":"a","question":"q"}]]', '1e400', '[1,]', '[', ']', '{"answer":"a","question":"q"}', '[{"answer":"a","question":"q"},{}]', '[{"answer":"a","question":"q"},{"answer":"b","question":"r"}]', '[{"answer":"a","question":"q"}] x', ' [ { "answer" : "a" , "question" : "q" } ] '])
  both(block(json));
for (const v of [undefined, null, 0, true, [], {}, 'ok', '']) {
  both(reply(row({answer: v})));
  both(reply(row({question: v})));
  both(reply(row({questionItemId: v})));
  both(reply(row(), row({questionItemId: v})));
}
both(reply({}));
both(reply({answer: 'a'}));
both(reply({question: 'q'}));
both(reply({answer: 'a', question: 'q'}));
both(reply({answer: '', question: ''}));
both(block('[{"answer":1,"answer":"a","question":"q"}]'));
both(block('[{"answer":"a","answer":1,"question":"q"}]'));
both(block('[{"answer":"a","question":"q","question":"r","questionItemId":5,"questionItemId":"x"}]'));
both(block('[{"__proto__":{"answer":"z"},"answer":"a","question":"q"}]'));
both(block('[{"__proto__":{"answer":"z","question":"z"}}]'));
both(block('[{"\\u0061nswer":"a","quest\\u0069on":"q","question\\u0049temId":"[\\"request_user_input_asyn\\u0063\\",\\"i\\",2]"}]'));
both(block('[{"Answer":"a","question":"q"}]'));
both(reply(row({question: 'has {answer} and {title}', answer: '{title} $& $1'})));
both(reply(row({question: '한글 질문 😀', answer: '답 \u{1F600}\n두 줄'})));
add(block('[{"answer":"\\ud800","question":"a\\udc00b\\ud83d\\ude00"}]'));
// leading and trailing white space: the full JS set; the first unit decides whether trimStart runs
for (const s of ['\n', '\t', ' ', '\r\n', '\v\f', ' ', '　', '\n        　﻿', ' ​', ' \u0085', ' ᠎', '\u0001', ' x', 'x', '.\n', ' Â', ' ‰', ' 、']) {
  both(s + reply(row()));
  both(reply(row()) + s);
  both(' ' + s + reply(row()) + s);
  add(block(s + S([row()]) + s, ''));
  add(s + 'x\n\n' + reply(row()));
}
// number tokens as the index
for (const n of ['0', '-0', '1', '7', '-1', '1.0', '1.5', '10.00', '1e2', '1E+2', '100e-2', '101e-2', '0.5e1', '0.05e1', '-0.0', '-0e5', '0e999999999999', '1e-1', '1e400', '1e-400', '-1e-400', '9007199254740991', '9007199254740992', '9007199254740993', '1e15', '1e16', '9.007199254740991e15', '1.0000000000000000001', '4503599627370496.5', '00', '01', '+1', '.5', '1.', '"1"', 'true', 'null', '[1]', '123456789012345678901234567890', '0.000000000000000000001e21', '1e1000000000000000000000'])
  both(block(S([row({questionItemId: `["${KIND}","i",${n}]`})])));
for (const q of ['[]', '[1]', `["${KIND}"]`, `["${KIND}","i"]`, `["${KIND}","i",1,2]`, `["${KIND}",1,1]`, `["other","i",1]`, `["${KIND}x","i",1]`, `{"0":"${KIND}","1":"i","2":1}`, `[["${KIND}","i",1]]`, `["${KIND}",["i"],1]`, `["${KIND}","i",{}]`, `["${KIND}","i",1] x`, ` [ "${KIND}" , "i" , 3 ] `, `[ "${KIND}","i", 3\n]\n`, '"x"', 'null', '', 'not json', `["${KIND}","",0]`, `[{},"i",1]`, `["${KIND}",{"a":[1,2]},1]`])
  both(reply(row({questionItemId: q})));
// nesting at and past the reader limit (KD-1)
for (const n of [125, 126, 127, 128, 129, 200]) {
  both(block(`[{"answer":"a","question":"q","x":${'['.repeat(n)}${']'.repeat(n)}}]`));
  both(reply(row({questionItemId: `["${KIND}","i",${'['.repeat(n)}${']'.repeat(n)}]`})));
}
// paragraphs
const B = reply(row());
const B2 = reply(row({question: 'second', answer: 'two'}), row({question: 'third'}));
for (const sep of ['\n\n', '\n', '\n\n\n', '\n\n\n\n', '\r\n\r\n', '\n \n', ' \n\n']) {
  both(`a${sep}${B}`);
  both(`${B}${sep}b`);
  both(`a${sep}${B}${sep}${B2}${sep}b`);
  both(`${B}${sep}${B2}`);
  both(`${sep}${B}${sep}`);
}
for (const s of [`a\n\n ${B}`, `a\n\n${B} `, `a\n\n${B} x`, `a\n\nx ${B}`, `a ${OPEN} b`, `a\n\n${OPEN}`, `a\n\n${OPEN}\n[]\n${CLOSE}`, `a\n\n${OPEN}\nbad\n${CLOSE}\n\n${B}`, `${OPEN}\n\n${CLOSE}`, `x<y<${OPEN.slice(1)}`, `< <send ${B}`, `a\n\n${B}\n`, `a\n\n${B}\n\n`, `\n\n\n${B}`, `${B}\nmore`, `a\n\n${OPEN}\n[{"answer":"a",\n\n"question":"q"}]\n${CLOSE}`])
  both(s);
for (const s of ['\n', '\n\n', '\n\n\n', 'a\n', 'a\n\nb']) both(s + OPEN);

const WORDS = ['', ' ', 'a', 'yes', '질문', '답', '"', '\\', '\n', '\t', '{title}', '{answer}', '\u{1F600}', ' ', OPEN, CLOSE, '<', '[', '}', 'answer'];
const text = () => Array.from({length: rnd(4)}, () => pick(WORDS)).join('');
function randomRow() {
  const o = {};
  if (chance(96)) o.answer = chance(97) ? text() : rnd(3);
  if (chance(96)) o.question = chance(97) ? text() : null;
  if (chance(70)) o.questionItemId = chance(75) ? id(text(), chance(85) ? rnd(5) : pick([-1, 1.5, 1e20, 'x'])) : chance(80) ? text() : rnd(3);
  if (chance(10)) o.extra = [1, {a: text()}];
  return o;
}
function randomBlock() {
  const rows = Array.from({length: chance(5) ? 0 : 1 + rnd(3)}, randomRow);
  let json = S(chance(8) && rows.length ? rows[0] : rows, null, chance(15) ? pick([1, '\t']) : undefined);
  if (chance(15)) {
    const at = rnd(json.length);
    json = json.slice(0, at) + pick(['', '"', '\\', ',', ']', '}', '[', 'x', ' ', '\n', '\x01', '\\u12']) + json.slice(at + rnd(2));
  }
  let b = block(json, chance(80) ? '\n' : pick(['', ' ', '\r\n', '　']));
  if (chance(4)) b = b.slice(0, rnd(b.length));
  if (chance(6)) b = pick([' ', '\n', ' ', 'x']) + b;
  if (chance(6)) b += pick([' ', '\n', '﻿', 'x']);
  return b;
}
function random() {
  const n = chance(50) ? 1 : rnd(5);
  const parts = Array.from({length: n}, () => chance(65) ? randomBlock() : text() + (chance(30) ? '\n' + text() : ''));
  return {text: parts.join(chance(85) ? '\n\n' : pick(['\n', '\n\n\n', ''])), en: chance(50)};
}

const line = c => `${JSON.stringify(answer(SPEC, c))}\t${JSON.stringify(answer(LAIR, c))}\t- ${c.en ? 1 : 0} x${Buffer.from(c.text.toWellFormed(), 'utf8').toString('hex')}`;

// ---- perf cells: display-S, display-M, display-L, parse-M ----
function cells() {
  const five = k => reply(...Array.from({length: 5}, (_, i) => row({question: `question ${k}-${i}: which option should be used?`, answer: `answer ${k}-${i}: the second one`, questionItemId: id(`item_${k}_${i}`, i)})));
  const plain = 'This is a plain request without any reply block. '.repeat(5).slice(0, 200);
  const long = Array.from({length: 40}, (_, i) => i % 4 === 1 ? five(i) : `Paragraph ${i}: some more text of the merged request.\nA second line of it.`).join('\n\n');
  return [{text: plain, en: false}, {text: five(0), en: false}, {text: long, en: false}, {text: five(0), en: false}];
}

if (values['print-cells']) {
  process.stdout.write(cells().map(line).join('\n') + '\n');
} else {
  const all = [...fixed, ...cells()];
  for (let i = 0; i < Number(values.random); i++) all.push(random());
  process.stdout.write(all.map(line).join('\n') + '\n');
  process.stderr.write(`${fixed.length} fixed (${fixedSpecial} special-character), 4 perf inputs, ${values.random} random, seed ${values.seed}`);
}
