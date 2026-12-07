// Lair 0e7fe6e4b src/backend/delegation/contract.ts (+ followup.ts remainingFollowups). Evaluates the exact source lines with stub texts
// (the host formats every text) and prints judged cases as JSON. Both files are read with `git show` or from --lair-copy DIR.
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { posix } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const commit = '0e7fe6e4b';
const mode = process.argv[2];
const copy = process.argv[3];
const seed = Number(process.argv[4] ?? 1);
const count = Number(process.argv[5] ?? 400);
const SHA = {
  'src/backend/delegation/contract.ts': '9eab76b610613581a01ff84d91051c4b37742d32e566dbefcf58a735eb1cfd44',
  'src/backend/delegation/followup.ts': '2508244a11379fe1f2a463c98f70914c999621b9872ae33d6dc6ce894254a2ae',
};
function read(file) {
  const source = copy
    ? readFileSync(posix.join(copy, file), 'utf8')
    : execFileSync('git', ['-C', process.env.LAIR_REPO ?? '/Users/spica4345/Projects/lair', 'show', `${commit}:${file}`], { encoding: 'utf8', maxBuffer: 1 << 28 });
  if (createHash('sha256').update(source).digest('hex') !== SHA[file]) throw Error(`Expected ${file} at ${commit}`);
  return source.split('\n');
}
const contract = read('src/backend/delegation/contract.ts');
const followup = read('src/backend/delegation/followup.ts');
function block(lines, first, last, starts) {
  const text = lines.slice(first - 1, last).join('\n');
  if (!text.trimStart().startsWith(starts)) throw Error(`Lair ${commit} cut changed at ${first}`);
  return text.replace(/^export /gm, '');
}
const parts = [
  block(followup, 289, 292, 'export function remainingFollowups'),
  block(contract, 18, 41, 'export function parseContractInput'), block(contract, 49, 59, 'function methodLines'),
  block(contract, 62, 91, 'export function workerTask'), block(contract, 94, 95, 'export const FOLLOWUP_CARRY_CHARS'),
  block(contract, 101, 132, 'export function carryReport'), block(contract, 270, 295, 'export function reportLines'),
  block(contract, 301, 305, 'export function receivingRule'), block(contract, 308, 311, 'export function followupChainLine'),
  block(contract, 314, 317, 'export function remainingLines'), block(contract, 320, 327, 'export function stillRunningLines'),
];
const lair = eval(stripTypeScriptTypes(`
  const CONTRACT_LIMITS = { doneItems: 5, doneChars: 200, returnsChars: 300 };
  const FOLLOWUP_LIMIT = 2;
  const DELEGATION_TEXT = { refuse: {}, contract: {}, followup: {}, report: {}, receive: {}, ability: { modeNames: {} } };
  const engineText = (text, _language) => text;
  ${parts.join('\n')}
  ({ DELEGATION_TEXT, parseContractInput, methodLines, workerTask, carryReport, reportLines, receivingRule, followupChainLine, remainingLines, stillRunningLines })
`));
const T = lair.DELEGATION_TEXT;
Object.assign(T.refuse, { badInput: 'BI', badDone: () => 'BD', badReturns: () => 'BR' });
Object.assign(T.contract, {
  finishNoShell: 'NS', shellLine: shell => (shell === 'sh' ? 'SL' : ''), finishShell: () => 'FS', finishParallel: 'FP', finishAll: 'FA', finishPartial: 'FPR',
  finishScope: 'FSC', goalHead: 'GH', scopeHead: 'SH', scopeLine: () => 'SCL', doneHead: 'DH', doneNone: 'DN', returnsHead: 'RH', returnsDefault: 'RD',
  finishHead: 'FH', reportHow: 'HOW', reportExample: () => 'EX', reportFields: 'FLD', writeConditions: 'WC',
});
Object.assign(T.report, { unstructured: 'UNSTR', line: () => 'LINE', formatIssue: 'ISSUE', missing: joined => joined, done: 'd', partial: 'p', blocked: 'b' });
Object.assign(T.followup, { chainLine: count => String(count), remaining: n => String(n) });
Object.assign(T.receive, { stillRunning: (_id, _mode, minutes) => String(minutes), allDone: 'ALL', notDone: 'NOT' });

const hexOf = v => Buffer.from(v).toString('hex');
const opt = v => v == null ? '-' : 'x' + hexOf(v);
const txt = v => 'x' + hexOf(v);
const pack = (xs, encode) => [xs.length, ...xs.flatMap(encode)];
const cases = [];
function emit(name, fields, answer, flag = '') {
  cases.push({ name, packet: [name, ...fields].join(' '), answer, kd: flag });
}
const wf = s => { const spec = s.toWellFormed(); return [spec, spec === s ? '' : 'KD-TO1']; };

// parse_contract_input. Real arguments are built from the typed fields the host reads.
function parseCase(command, given, isList, allStrings, items, rgiven, isString, text) {
  const args = {};
  if (given) args.done = !isList ? 'not a list' : allStrings ? items : [...items, 5];
  if (rgiven) args.returns = isString ? text : 7;
  const out = lair.parseContractInput(args, command ? 'command' : 'research', 'ko');
  const answer = out.error
    ? `${out.error};0;;-`
    : `-;${out.contract.doneSource === 'input' ? 1 : 0};${out.contract.done.map(txt).join(',')};${out.contract.returns === undefined ? '-' : txt(out.contract.returns)}`;
  emit('parse', [Number(command), Number(given), Number(isList), Number(allStrings), ...pack(items, txt), Number(rgiven), Number(isString), txt(text)], answer);
}
function capsOf(shell, files) { return { shell: shell ? 'sh' : 'none', commandOutputLimit: 1, files: files ? 'read' : 'none' }; }
const METHOD = { NS: 'N', SL: 'S', FS: 'F', FP: 'P' };
function methodCase(shell, shellLine, files) {
  const t = { ...T.contract, shellLine: () => (shellLine ? 'SL' : '') };
  emit('method', [shell, Number(shellLine), Number(files)], lair.methodLines(capsOf(shell, files), t).map(l => METHOD[l]).join(','));
}
const FINISH = { FA: 'A', NS: 'N', SL: 'S', FS: 'F', FP: 'P', FPR: 'R', FSC: 'C' };
const PARTS = { CARRY: 'carry', BASE: 'base', TASK: 'task', WC: 'wc', GH: 'goal' };
const MODES = ['research', 'generate', 'check', 'write'];
function task(modeIndex, doneAny, hasReturns, hasFolder, hasCarry, hasBaseline, caps, shellLine) {
  const saved = T.contract.shellLine;
  T.contract.shellLine = () => (shellLine ? 'SL' : '');
  const out = lair.workerTask({ task: 'TASK', folder: hasFolder ? 'F' : undefined, mode: MODES[modeIndex], contract: { done: doneAny ? ['d'] : [], returns: hasReturns ? 'r' : undefined },
    runId: 'R', language: 'ko', capabilities: caps, carry: hasCarry ? 'CARRY' : undefined, baseline: hasBaseline ? 'BASE' : undefined });
  T.contract.shellLine = saved;
  return out.split('\n\n');
}
function partsCase(modeIndex, ...flags) {
  const [doneAny, hasReturns, hasFolder, hasCarry, hasBaseline] = flags;
  const names = task(modeIndex, ...flags, undefined, false).map(part => {
    if (part === 'DH\nDN') return 'donenone';
    if (part.startsWith('DH\n')) return 'done';
    if (part === 'RH\nRD') return 'retdef';
    if (part.startsWith('RH\n')) return 'ret';
    if (part.startsWith('GH\n')) return 'goal';
    if (part.startsWith('SH\n')) return 'scope';
    if (part.startsWith('FH\n')) return 'finish';
    if (part.startsWith('HOW\n')) return 'how';
    return PARTS[part] ?? part;
  });
  emit('parts', [modeIndex, ...flags.map(Number)], names.join(','));
}
function finishCase(generate, hasCaps, shell, shellLine, files) {
  const part = task(generate ? 1 : 0, false, false, false, false, false, hasCaps ? capsOf(shell, files) : undefined, shellLine).find(p => p.startsWith('FH\n'));
  const names = part.split('\n').slice(1).map(l => FINISH[l.slice(2)]);
  emit('finish', [Number(generate), Number(hasCaps), shell, Number(shellLine), Number(files)], names.join(','));
}
function carryCase(texts, structured, summary, missing, evidence, body) {
  const [head, outcome, summaryLabel, missingLabel, evidenceLabel, noFormat, bodyLabel, notFull, priority] = texts;
  Object.assign(T.followup, { carryHead: head, outcome: () => outcome, summaryLabel, missingLabel, evidenceLabel, noFormat, bodyLabel, notFull, priority });
  const prev = { body, reportState: structured ? 'structured' : 'unstructured', report: structured ? { outcome: 'done', summary, missing, evidence } : undefined };
  const [spec, flag] = wf(lair.carryReport(prev, 'ko'));
  emit('carry', [...texts.map(txt), Number(structured), txt(summary), ...pack(missing, m => [txt(m.item), txt(m.reason)]), ...pack(evidence, txt), txt(body)], txt(spec), flag);
}
const OUTCOMES = ['done', 'partial', 'blocked', 'empty', 'unstructured'];
// missing entries: [ok, item, reason] with reason a string, null (absent) or 5 (not a string)
function reportCase(outcomeIndex, runs, ok, issues, missing) {
  const entries = missing.map(([good, item, reason]) => good ? { item, reason: reason ?? undefined } : [null, { item: 5 }, 'text'][item.length % 3]);
  const last = ok ? { report: { summary: 's', missing: entries, formatIssues: issues ? ['x'] : [] } } : { report: undefined };
  const out = lair.reportLines({ outcome: outcomeIndex === null ? undefined : OUTCOMES[outcomeIndex], runs: Array.from({ length: runs }, (_, i) => (i === runs - 1 ? last : {})) }, 'ko');
  let answer;
  if (out === undefined) answer = 'N';
  else if (out === 'UNSTR') answer = 'U';
  else {
    const first = 'LINE' + (issues ? ' ISSUE' : '');
    if (!out.startsWith(first)) throw Error('unexpected report line shape');
    const rest = out.length > first.length ? out.slice(first.length + 1) : '';
    answer = `L${issues ? 1 : 0};${txt(rest)}`;
  }
  emit('report', [outcomeIndex === null ? '-' : outcomeIndex, runs, Number(ok), Number(issues),
    ...pack(missing, ([good, item, reason]) => [Number(good), txt(item), opt(reason)])], answer);
}
function ruleCase(slots) {
  const out = lair.receivingRule(slots.map(([set, outcome]) => (set ? OUTCOMES[outcome] : undefined)), 'ko');
  emit('rule', pack(slots, ([set, outcome]) => [Number(set), outcome]), out === undefined ? '-' : out === 'ALL' ? 'A' : 'N');
}
function chainCase(hasOf, countValue) {
  const out = lair.followupChainLine({ followupOf: hasOf ? 'abcdef12' : undefined, followupCount: countValue ?? undefined }, 'ko');
  emit('chain', [Number(hasOf), countValue === null ? '-' : countValue], out === undefined ? '-' : out);
}
function remainingCase(items) {
  const lines = lair.remainingLines(items.map(([id, command, followupCount]) => ({ id, mode: command ? 'command' : 'research', followupCount: followupCount ?? undefined })), 'ko');
  const answer = lines.map(line => { const at = line.lastIndexOf(': '); return `${txt(wf(line.slice(0, at))[0])}:${line.slice(at + 2)}`; }).join(';');
  const flag = lines.some(line => wf(line)[1]) ? 'KD-TO1' : '';
  emit('remaining', pack(items, ([id, command, c]) => [txt(id), Number(command), c === null ? '-' : c]), answer, flag);
}
function stillCase(created, now) {
  const [out] = lair.stillRunningLines([{ id: 'abcdefgh', mode: 'research', createdAt: created === null ? 'not a date' : new Date(created).toISOString() }], now, 'ko');
  emit('still', [created === null ? '-' : created, now], out);
}

const W = 'x'; // placeholder text
const TEXTS = ['[carry]', '[outcome]', '요약', '빠진 것', '근거', '[형식 없음]', '본문', '[전문 아님]', '[우선]'];
const filler = (n, unit = 'ab가😀 ') => unit.repeat(Math.ceil(n / unit.length)).slice(0, n);
if (mode === 'perf') {
  const miss = Array.from({ length: 4 }, (_, i) => ({ item: `항목 ${i} 😀`, reason: `이유 ${i}` }));
  carryCase(TEXTS, true, filler(2000), miss, Array.from({ length: 40 }, (_, i) => `근거 ${i} ${filler(100)}`), filler(20000));
  carryCase(TEXTS, true, filler(2000), miss, Array.from({ length: 400 }, (_, i) => `근거 ${i} ${filler(100)}`), filler(200000));
  parseCase(false, true, true, true, Array.from({ length: 5 }, (_, i) => '  ' + filler(200 - i) + '  \n'), true, true, ' ' + filler(300) + ' ');
  reportCase(0, 3, true, true, Array.from({ length: 200 }, (_, i) => [true, `항목 ${i} 😀`, i % 2 ? `이유 ${i}` : null]));
  methodCase(1, true, true); finishCase(false, true, 1, true, true); partsCase(0, true, true, true, true, true);
  ruleCase(Array.from({ length: 8 }, () => [true, 0]));
  chainCase(true, 1); remainingCase([['abcdefgh1234', false, 1], ['가나다😀라마바사아', true, null]]); stillCase(1700000000000, 1700000600000);
} else {
  for (const shell of [0, 1]) for (const shellLine of [false, true]) for (const files of [false, true]) methodCase(shell, shellLine, files);
  for (const generate of [false, true]) for (const hasCaps of [false, true]) for (const shell of [0, 1]) for (const shellLine of [false, true]) for (const files of [false, true])
    finishCase(generate, hasCaps, shell, shellLine, files);
  for (let m = 0; m < 4; m++) for (let f = 0; f < 32; f++) partsCase(m, !!(f & 1), !!(f & 2), !!(f & 4), !!(f & 8), !!(f & 16));
  // parse: counts, lengths, the JS white space set
  const ws = ['\u0009', '\u000a', '\u000b', '\u000c', '\u000d', ' ', ' ', ' ', ' ', ' ', ' ', ' ', ' ', ' ', ' ', '　', '﻿'];
  const notWs = ['\u0085', '᠎', '​', '‌', '⁠', '¡', '、', '￾', 'a'];
  const emptyList = [[], [''], ['  '], ['　﻿'], ['a', '', 'b'], ['a', ' ', '\n']];
  for (const command of [false, true]) for (const done of [null, 'list']) for (const returns of [null, 'string'])
    parseCase(command, done !== null, true, true, done ? ['a', 'b'] : [], returns !== null, true, returns ? 'r' : '');
  parseCase(false, true, false, true, ['a'], false, true, '');
  parseCase(false, true, true, false, ['a', 'b'], false, true, '');
  parseCase(false, false, true, true, [], true, false, 'r');
  parseCase(true, true, false, false, [], true, false, 'r');
  for (const list of emptyList) parseCase(false, true, true, true, list, false, true, '');
  for (const n of [1, 4, 5, 6, 7]) parseCase(false, true, true, true, Array.from({ length: n }, (_, i) => 'item' + i), false, true, '');
  parseCase(false, true, true, true, ['a', '', 'b', ' ', 'c', '\n', 'd', 'e', 'f'], false, true, '');
  parseCase(false, true, true, true, ['a', '', 'b', ' ', 'c', '\n', 'd', 'e', 'f', 'g'], false, true, '');
  for (const n of [1, 199, 200, 201, 202]) for (const unit of ['a', '😀', '가', 'a😀']) {
    const item = unit.repeat(n);
    parseCase(false, true, true, true, [item], false, true, '');
    parseCase(false, true, true, true, [' ' + item + '　'], false, true, '');
  }
  for (const n of [1, 299, 300, 301, 302]) for (const unit of ['a', '😀', '가', 'a😀']) {
    const text = unit.repeat(n);
    parseCase(false, false, true, true, [], true, true, text);
    parseCase(false, false, true, true, [], true, true, '\n ' + text + ' ﻿');
  }
  for (const space of ws) {
    parseCase(false, true, true, true, [space + 'a' + space, space], true, true, space + 'r' + space);
    parseCase(false, true, true, true, [space.repeat(3)], true, true, space.repeat(400));
  }
  for (const other of notWs) {
    parseCase(false, true, true, true, [other], true, true, other);
    parseCase(false, true, true, true, [other + 'a' + other, ' ' + other + ' '], true, true, ' ' + other + other + ' ');
  }
  parseCase(false, true, true, true, ['a  b', ' a\tb\n'], true, true, 'r  s');
  // carry: sizes around the 6000 and 4000 limits, and the three loops
  const mk = (n, unit) => filler(n, unit);
  const baseTexts = TEXTS;
  for (const structured of [false, true]) {
    carryCase(baseTexts, structured, '', [], [], '');
    carryCase(baseTexts, structured, '요약 글', [{ item: '항목', reason: '이유' }, { item: '항목2', reason: '' }], ['근거1', '근거2'], '본문 글');
    carryCase(baseTexts, structured, '요약 글', [], [], mk(4000, 'a'));
    carryCase(baseTexts, structured, '요약 글', [], [], mk(4001, 'a'));
    carryCase(baseTexts, structured, '요약 글', [], [], mk(3999, 'a'));
    carryCase(baseTexts, structured, '', [], [], mk(5000, '😀'));
    carryCase(baseTexts, structured, '😀'.repeat(50), [], [], mk(4001, '😀'));
  }
  // exact 5999 / 6000 / 6001 / 6002 totals: tune the summary (body loop), then the evidence count (evidence loop), then the body of 0 (summary loop)
  const lengthOf = (...args) => { carryCase(...args); return cases.pop(); };
  const total = (args) => { const [texts, structured, summary, missing, evidence, body] = args;
    Object.assign(T.followup, { carryHead: texts[0], outcome: () => texts[1], summaryLabel: texts[2], missingLabel: texts[3], evidenceLabel: texts[4], noFormat: texts[5], bodyLabel: texts[6], notFull: texts[7], priority: texts[8] });
    return lair.carryReport({ body, reportState: structured ? 'structured' : 'unstructured', report: structured ? { outcome: 'done', summary, missing, evidence } : undefined }, 'ko').length; };
  for (const unit of ['a', '😀', 'ab😀']) {
    for (const bodyLen of [4000, 4001, 3000]) {
      const probe = s => [baseTexts, true, mk(s, unit), [{ item: '빠짐', reason: '이유' }], ['근거'], mk(bodyLen, unit)];
      const c = total(probe(100)) - 100;
      for (let d = -3; d <= 3; d++) carryCase(...probe(6000 - c + d));
    }
    const probeE = e => [baseTexts, true, mk(50, unit), [], Array.from({ length: e }, () => mk(99, unit)), ''];
    for (let e = 0; e < 70; e++) if (Math.abs(total(probeE(e)) - 6000) <= 150) carryCase(...probeE(e));
    const probeS = s => [baseTexts, true, mk(s, unit), [{ item: '빠짐', reason: '' }], [], ''];
    const c2 = total(probeS(100)) - 100;
    for (let d = -3; d <= 3; d++) carryCase(...probeS(6000 - c2 + d));
    const probeEv = k => [baseTexts, true, mk(900, unit), [], Array.from({ length: 6 }, (_, i) => mk(k, unit)), ''];
    for (let k = 1; k <= 1500; k++) { const t = total(probeEv(k)); if (t >= 5999 && t <= 6002) carryCase(...probeEv(k)); }
  }
  // body just over the total with a fixed summary and evidence
  for (let n = 3800; n <= 4000; n += 1) {
    const args = [baseTexts, true, mk(900, 'ab가'), [{ item: '빠짐', reason: '이유' }], Array.from({ length: 3 }, (_, i) => mk(300 + i, 'x😀')), mk(n, 'a😀가')];
    carryCase(...args);
  }
  for (let n = 0; n <= 40; n++) carryCase(baseTexts, true, mk(300 + n, 'ab😀'), [{ item: mk(1400, 'm'), reason: '이유' }], Array.from({ length: 8 }, (_, i) => mk(300 + i * 40, 'x😀')), mk(4000, 'b'));
  for (let n = 5400; n <= 6600; n += 7) carryCase(baseTexts, true, mk(n, 'ab😀'), [{ item: '빠짐', reason: '' }], [], '');
  for (let n = 5400; n <= 6600; n += 7) carryCase(baseTexts, true, mk(900, 'ab😀'), [{ item: '빠짐', reason: '' }], Array.from({ length: 4 }, () => mk(n / 4, 'x😀')), '');
  carryCase(baseTexts, true, mk(7000, 'a'), [], Array.from({ length: 30 }, () => mk(100, 'e')), mk(9000, 'b'));
  carryCase(baseTexts, true, mk(9000, '😀'), [{ item: mk(3000, 'm'), reason: mk(3500, 'r') }], Array.from({ length: 10 }, () => mk(500, '😀')), mk(9000, '😀'));
  carryCase(baseTexts, true, mk(900, 'a'), [{ item: mk(6500, 'm'), reason: 'r' }], ['e1', 'e2'], mk(1000, 'b'));
  carryCase(TEXTS.map(t => t.repeat(10)), true, mk(3000, 'a😀'), [{ item: '항목', reason: '이유' }], ['e'], mk(5000, 'b😀'));
  // report lines
  for (const outcome of [null, 0, 1, 2, 3, 4]) for (const runs of [0, 1, 3]) for (const ok of [false, true]) for (const issues of [false, true]) {
    reportCase(outcome, runs, ok, issues, []);
    reportCase(outcome, runs, ok, issues, [[true, '항목', '이유'], [false, 'x', null], [true, '둘째', null], [true, '셋째', ''], [false, 'xy', null], [false, 'xyz', null], [true, '넷째', '😀']]);
  }
  reportCase(0, 1, true, false, [[true, 'a', null]]);
  reportCase(1, 1, true, true, [[false, 'b', null], [true, 'a; b', 'c; d']]);
  // receiving rule
  ruleCase([]);
  for (let outcome = 0; outcome < 5; outcome++) { ruleCase([[true, outcome]]); ruleCase([[true, 0], [true, outcome]]); ruleCase([[false, outcome]]); ruleCase([[true, 0], [false, 0], [true, outcome]]); }
  ruleCase([[true, 0], [true, 0], [true, 0]]);
  // chain / remaining / still
  for (const hasOf of [false, true]) for (const c of [null, 0, 1, 2, 3, 40, -1]) chainCase(hasOf, c);
  for (const command of [false, true]) for (const c of [null, 0, 1, 2, 3, 5, 1000000, -1, -1000000000]) remainingCase([['abcdefghij', command, c]]);
  for (const id of ['', 'a', 'abcdefg', 'abcdefgh', 'abcdefghi', '가나다라마바사아자', '😀😀😀😀😀', 'abcdefg😀', 'abcdef😀', 'abcdefgh😀', '😀abcdef', '😀abcdefg', '😀a😀b😀c'])
    remainingCase([[id, false, 1]]);
  remainingCase([]);
  remainingCase([['abcdefgh', false, 0], ['가나다라마바사아자', true, 3], ['😀😀😀😀😀', false, 2], ['', false, null]]);
  const base = 1700000000000;
  for (const [created, now] of [[null, 0], [null, base], [base, base], [base, base - 1], [base, base + 1], [base, base + 59999], [base, base + 60000], [base, base + 60001],
    [base, base + 120000], [base, base + 3600000], [base, base + 86400000 * 3 + 7], [0, base], [-1, base], [base, 0], [-base, base], [0, 0], [1, 60001], [1, 60002],
    [-4400000000000000, 4400000000000000], [4400000000000000, -4400000000000000], [0, 4400000000000000]]) stillCase(created, now);
  let state = seed >>> 0;
  const pick = max => { state = (Math.imul(state, 1664525) + 1013904223) >>> 0; return (state >>> 8) % max; };
  const many = (f, max = 8) => Array.from({ length: pick(max) }, f);
  const atoms = ['a', 'b', ' ', '  ', '\n', '\t', '가', '😀', '#', '-', ';', ':', '/', ' ', '　', '﻿', ' ', '\u0085', '​', 'x'];
  const text = n => many(() => atoms[pick(atoms.length)], n).join('');
  const big = max => { const u = ['a', '😀', '가', 'ab😀', 'x ']; return u[pick(u.length)].repeat(pick(max)); };
  const ids = ['', 'a', 'abcdefgh', 'abcdefghi', '가나다라마바사아자', '😀😀😀😀😀', 'abcdefg😀', 'abcdef😀😀'];
  for (let i = 0; i < count; i++) {
    parseCase(pick(5) === 0, pick(4) !== 0, pick(8) !== 0, pick(8) !== 0, many(() => (pick(3) ? text(5) : big(260)), 8), pick(3) !== 0, pick(8) !== 0, pick(3) ? text(5) : big(350));
    const n = pick(2) ? 'x' : '😀';
    carryCase(TEXTS.map(t => (pick(4) ? t : t + text(3))), pick(5) !== 0, big(pick(3) ? 400 : 3000), many(() => ({ item: text(12) + big(pick(3) ? 20 : 300), reason: pick(2) ? '' : text(8) }), 8),
      many(() => text(6) + big(pick(3) ? 30 : 400), 30), big(pick(4) ? 2000 : 9000) + n);
    reportCase(pick(7) === 6 ? null : pick(5), pick(3), pick(4) !== 0, pick(2) === 0, many(() => [pick(3) !== 0, text(5), pick(3) === 0 ? null : text(5)], 8));
    ruleCase(many(() => [pick(5) !== 0, pick(5)], 6));
    chainCase(pick(2) === 0, pick(3) === 0 ? null : pick(8) - 2);
    remainingCase(many(() => [pick(3) ? ids[pick(ids.length)] : text(10), pick(3) === 0, pick(3) === 0 ? null : pick(9) - 3], 5));
    const created = pick(5) === 0 ? null : base + pick(7200000) - 3600000;
    stillCase(created, base + pick(8000000) - 1000000);
  }
}
process.stdout.write(JSON.stringify(cases));
