import assert from 'node:assert/strict';
import {readFileSync, writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {join} from 'node:path';

// Source lines 17–98 at Lair 8bd72631. The strings retain the original source verbatim.
const pinned = [
  "/** 바뀐 구간: 옛 값의 [a,b) 가 길이 ins 인 새 글로 바뀌었다. */",
  "interface Region { a: number; b: number; ins: number }",
  "/** 입력 직전의 값과 선택. */",
  "interface Edit { value: string; start: number; end: number; type: string }",
  "",
  "export interface ChatRefFieldOptions {",
  "  /** 범위마다 칩 하나를 그릴 줄. 없으면 칩 없이 범위만 든다(큐 편집 모달). */",
  "  chipsHost?: HTMLElement;",
  "  /** 편집으로 참조가 풀렸을 때(조합 중이면 조합이 끝난 뒤) 안내용으로 부른다. */",
  "  onReleased?: () => void;",
  "  /** 칩 줄 내용이 바뀐 뒤 부른다(입력창이 칩 줄 자리를 다시 정한다). */",
  "  onChipsChanged?: () => void;",
  "}",
  "",
  "/** 앱 안 복사·붙여넣기에서 원문을 잃지 않게 싣는 형식. */",
  "const CLIPBOARD_TYPE = 'application/x-lair-chat-ref';",
  "/** 실행 취소·다시 실행으로 되살릴 수 있게 남기는 입력칸 상태(값과 범위)의 수와 값 총길이 상한. */",
  "const HISTORY_KEPT = 50;",
  "const HISTORY_CHARS = 200000;",
  "/** 정규화 때 커서 자리를 알아내려고 계산용 사본에만 넣는 표식(선택 시작·끝). */",
  "const MARK_START = '\\uE000';",
  "const MARK_END = '\\uE001';",
  "",
  "const sameSpans = (a: Span[], b: Span[]): boolean =>",
  "  a.length === b.length && a.every((span, index) => span.start === b[index].start && span.end === b[index].end && span.id === b[index].id && span.title === b[index].title && span.n === b[index].n);",
  "",
  "/** 쓰는 번호가 아닌 가장 작은 양의 정수. */",
  "const pickNumber = (used: Iterable<number>): number => {",
  "  const taken = new Set(used);",
  "  let n = 1;",
  "  while (taken.has(n)) n += 1;",
  "  return n;",
  "};",
  "/** 원문 속 참조 하나(chat-ref.ts 의 REF 와 같은 꼴). 이 위치에서 시작하는 길이를 잰다. */",
  "const REF_AT = /@\\[(?:\\\\[\\\\[\\]]|[^\\\\[\\]\\n])*\\]\\(chat:[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\\)/y;",
  "",
  "/** 입력칸에 보이는 제목. chatRefText 와 같이 줄바꿈은 공백이고 이스케이프는 없다. */",
  "const visibleTitle = (title: string): string => title.replace(/\\s*[\\r\\n]+\\s*/g, ' ');",
  "",
  "/** 원문 → 보이는 값과 범위. \"@[\" 가 없으면 그대로다. 코드 안 참조는 splitChatRefs 가 가려 글로 남는다. 번호는 used·known 과 겹치지 않게 작은 것부터 매기고, 원문 순서대로 같은 참조(id·제목)가 known 에 있으면 그 번호와 표지 글을 그대로 쓴다. */",
  "function toVisible(raw: string, mark: MarkerMaker, used: number[], known: Span[] = []): { value: string; spans: Span[] } {",
  "  if (!raw.includes('@[')) return { value: raw, spans: [] };",
  "  let value = '';",
  "  const spans: Span[] = [];",
  "  const taken = used.concat(known.map(span => span.n));",
  "  let from = 0;",
  "  for (const piece of splitChatRefs(raw)) {",
  "    if ('text' in piece) { value += piece.text; continue; }",
  "    const title = visibleTitle(piece.title);",
  "    const kept = known.findIndex((span, index) => index >= from && span.id === piece.id && span.title === title);",
  "    if (kept >= 0) from = kept + 1;",
  "    const n = kept >= 0 ? known[kept].n : pickNumber(taken);",
  "    if (kept < 0) taken.push(n);",
  "    const label = kept >= 0 ? known[kept].label : mark(n, title);",
  "    spans.push({ start: value.length, end: value.length + label.length, title, id: piece.id, n, label });",
  "    value += label;",
  "  }",
  "  return { value, spans };",
  "}",
  "",
  "/** 옛 값의 [a,b) 가 길이 ins 의 글로 바뀐 것을 범위에 반영한다. 앞은 그대로, 뒤는 옮기고, 겹치면 푼다. */",
  "function shift(spans: Span[], { a, b, ins }: Region): { kept: Span[]; lost: Span[] } {",
  "  const delta = ins - (b - a);",
  "  const kept: Span[] = [];",
  "  const lost: Span[] = [];",
  "  for (const span of spans) {",
  "    if (span.end <= a) kept.push(span);",
  "    else if (span.start >= b) kept.push(delta ? { ...span, start: span.start + delta, end: span.end + delta } : span);",
  "    else lost.push(span);",
  "  }",
  "  return { kept, lost };",
  "}",
  "",
  "/** 앞 값과 지금 값의 같은 앞부분·뒷부분으로 바뀐 구간 하나를 구한다. */",
  "function compareRegion(prev: string, value: string): Region {",
  "  const max = Math.min(prev.length, value.length);",
  "  let head = 0;",
  "  while (head < max && prev.charCodeAt(head) === value.charCodeAt(head)) head += 1;",
  "  let tail = 0;",
  "  while (tail < max - head && prev.charCodeAt(prev.length - 1 - tail) === value.charCodeAt(value.length - 1 - tail)) tail += 1;",
  "  return { a: head, b: prev.length - tail, ins: value.length - tail - head };",
  "}"
];
const [directory, work, mode, input, lane] = process.argv.slice(2);
if (mode === 'check') {
  const expected = readFileSync(join(work, 'expected.txt'), 'utf8').trimEnd().split('\n');
  const actual = readFileSync(input, 'utf8').trimEnd().split('\n');
  assert.equal(actual.length, expected.length, 'answer count');
  let differences = 0;
  for (let i = 0; i < expected.length; i++) {
    const answer = actual[i].split('\t')[Number(lane)];
    if (answer !== expected[i]) {
      if (differences < 5) console.error(`case ${i + 1}: expected ${expected[i]}, got ${answer}`);
      differences++;
    }
  }
  console.log(`${expected.length} cases, ${differences} differences`);
  process.exit(differences === 0 ? 0 : 1);
}

const lines = readFileSync(join(directory, 'src/renderer/chat-ref-field.ts'), 'utf8').split(/\r?\n/);
pinned.forEach((line, i) => assert.equal(lines[i + 16], line, `pinned source line ${i + 17}`));
const excerpt = (first, last) => lines.slice(first - 1, last).join('\n');
let pieces;
const oracle = new Function('splitChatRefs', stripTypeScriptTypes([
  excerpt(40, 41), excerpt(44, 49), excerpt(54, 54), excerpt(57, 75), excerpt(78, 88), excerpt(91, 98),
].join('\n'), {mode: 'strip'}) +
  '\nreturn {sameSpans, pickNumber, visibleTitle, toVisible, shift, compareRegion};')(() => pieces);

const [seed, count] = input.split(':').map(Number);
let state = seed >>> 0;
const rand = n => {
  state = (Math.imul(1664525, state) + 1013904223) >>> 0;
  return (state >>> 8) % n;
};
const pick = xs => xs[rand(xs.length)];
const list = (n, fn) => Array.from({length: n}, (_, i) => fn(i));
const alphabet = ['😀', '😁', '🨀', 'a', 'é', '한', '\0', '𐀀', '𐐀'];
const str = () => list(rand(9), () => pick(alphabet)).join('');
const ids = ['a', 'b', '한', ''];
const spaces = [' ', '\t', '\v', '\f', '\r', '\n', '\u00a0', '\u1680',
  ...list(11, i => String.fromCharCode(0x2000 + i)), '\u2028', '\u2029', '\u202f', '\u205f',
  '\u3000', '\ufeff', '\u0085', '\u180e', '\u200b'];
const cases = [];
const answers = [];
const hex = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const ints = xs => 'v' + xs.join(',');
const strings = xs => 'v' + xs.map(hex).join(',');
function add(args, answer) {
  cases.push(args.join('\t'));
  answers.push(answer);
}
const region = r => ints([r.a, r.b, r.ins]);
const compare = (p, v) => add(['compare', hex(p), hex(v)], region(oracle.compareRegion(p, v)));

const small = ['', ...alphabet, ...alphabet.flatMap(a => alphabet.map(b => a + b))];
for (const p of small) for (const v of small) compare(p, v);
for (let i = 0; i < Math.max(10000, count); i++) {
  const p = str(), v = str(), head = str(), tail = str();
  compare(head + p + tail, head + v + tail);
}
for (const title of ['', '\r', '\r\n', '[\\]', '😀\n한', ...spaces.flatMap(s => [s, s + '\r' + s, 'a' + s + '\n' + s + 'b'])]) {
  add(['title', hex(title)], hex(oracle.visibleTitle(title)));
}

const span = (i = 0) => ({start: i, end: i + 1, n: i + 1, id: 'a', title: 'é', label: 'ignored'});
const columns = spans => ['start','end','n','id','title'].map(
  (key, i) => (i < 3 ? ints : strings)(spans.map(s => s[key])));
const same = (a,b) => add(['same', ...columns(a), ...columns(b)], Number(oracle.sameSpans(a,b)));
same([], []);
same([span()], []);
for (const key of Object.keys(span())) {
  same([span()], [{...span(), [key]: typeof span()[key] === 'string' ? '' : 99}]);
}
add(['same', 'v', 'v1', 'v', 'v', 'v', 'v', 'v', 'v', 'v', 'v'], 0);
for (const used of [[], [1], [2], [-1, 0, 1, 1, 3], list(2048, i => i + 1)]) {
  add(['pick', ints(used)], oracle.pickNumber(used));
}

function shift(spans, r) {
  const flat = spans.flatMap(s => {
    const result = oracle.shift([s], r);
    if (result.lost.length) return [2, s.start, s.end];
    const [shifted] = result.kept;
    return [s.end <= r.a ? 0 : 1, shifted.start, shifted.end];
  });
  add(['shift', ...columns(spans).slice(0, 2), r.a, r.b, r.ins], ints(flat));
}
shift([], {a: 0, b: 0, ins: 0});
shift([span(0), span(1), span(2), {...span(1), end: 1}], {a: 1, b: 2, ins: 4});
shift([span(0), span(1), span(2)], {a: 1, b: 2, ins: 1});
shift([span(0), span(1), span(2)], {a: 0, b: 2, ins: 0});
add(['shift', 'v9223372036854775807', 'v9223372036854775807', 0, 0, 1],
  'v2,9223372036854775807,9223372036854775807');

const ref = (id, title) => ({id, title});
const text = text => ({text});
function visible(inputPieces, used, known) {
  pieces = inputPieces;
  const raw = pieces.map(p => 'text' in p ? p.text : '@[').join('');
  const mark = (n, title) => `😀[${n}] ${title}`;
  const {value, spans} = oracle.toVisible(raw, mark, used, known);
  const kinds = ints(pieces.map(p => Number(!('text' in p))));
  const texts = strings(pieces.map(p => p.text ?? p.title));
  const numbers = spans.flatMap(s => [known.findIndex(k => k.label === s.label), s.n]);
  add(['numbers', kinds, texts, strings(pieces.map(p => p.id ?? '')), ints(used),
    ints(known.map(k => k.n)), strings(known.map(k => k.id)), strings(known.map(k => k.title))], ints(numbers));
  const labels = strings(spans.map(s => s.label));
  add(['value', kinds, texts, labels], hex(value));
  add(['spans', kinds, texts, labels], ints(spans.flatMap(s => [s.start, s.end])));
}
visible([], [], []);
visible([text('😀@[é')], [], []);
visible([text('한'), ref('a', 'x \n '), ref('b', '😀'), ref('a', 'x '), ref('a', 'x ')], [1, 3], [
  {...span(), id: 'a', title: 'x ', n: 2, label: 'known0'},
  {...span(), id: 'a', title: 'x ', n: 3, label: ''},
]);
visible([ref('b','x'), ref('a','x'), ref('b','x')], [], [
  {...span(), id: 'a', title: 'x', n: 7, label: 'known0'},
  {...span(), id: 'b', title: 'x', n: 8, label: 'known1'},
]);
add(['numbers', 'v1', 'v', 'vx', 'v', 'v', 'v', 'v'], 'v');
add(['numbers', 'v1', 'vx', 'vx', 'v', 'v1', 'v', 'v'], 'v');
for (const [k, t, l] of [['v1','vx','v'], ['v0','vx','vx'], ['v1','v','vx']]) {
  add(['value', k, t, l], 'x');
  add(['spans', k, t, l], 'v');
}

const titles = ['', 'a', 'é', '한', '😀', 'x ', 'x\n', ' \r\n '];
for (let i = 0; i < count; i++) {
  const used = list(rand(16), () => rand(17) - 2);
  add(['pick', ints(used)], oracle.pickNumber(used));
  const title = list(rand(14), () => pick([...spaces, ...alphabet, '[', ']', '\\'])).join('');
  add(['title', hex(title)], hex(oracle.visibleTitle(title)));
  const rows = list(rand(10), () => {
    const start = rand(15);
    return {...span(start), end: start + rand(6), id: pick(ids), title: pick(titles)};
  });
  const a = rand(15);
  shift(rows, {a, b: a + rand(6), ins: rand(10)});
  const other = rows.map(s => ({...s}));
  if (other.length && rand(2)) {
    const row = pick(other), key = pick(['start', 'end', 'n', 'id', 'title']);
    row[key] = typeof row[key] === 'number' ? 99 : 'changed';
  }
  same(rows, other);
  const known = list(rand(10), j => ({...span(), id: pick(ids), title: oracle.visibleTitle(pick(titles)),
    n: rand(10) + 1, label: `known${j}é😀`}));
  visible(list(rand(12), () => rand(3) ? ref(pick(ids), pick(titles)) : text(str())), used, known);
}
writeFileSync(join(work, 'cases.txt'), cases.join('\n') + '\n');
writeFileSync(join(work, 'expected.txt'), answers.join('\n') + '\n');
console.log(`Pinned Lair source matched, ${cases.length} cases generated`);
