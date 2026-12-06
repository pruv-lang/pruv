import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { parseArgs } from 'node:util';

const { values } = parseArgs({ options: {
  'lair-copy': { type: 'string' }, seed: { type: 'string', default: '1' },
  random: { type: 'string', default: '100' },
} });
const path = 'src/backend/requests/local-handoff.ts';
const lines = (values['lair-copy']
  ? readFileSync(join(values['lair-copy'], path), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO || join(homedir(), 'Projects/lair'),
    'show', 'b7af0679:' + path], { encoding: 'utf8' })).split(/\r?\n/);
const pins = [
  [
    10,
    [
      "const TEXT = {",
      "  head: { ko: /* i18n-keep: 사용자 입력 칸에 들어가는 초안 글 */ '[이전 대화에서 이어 가는 지시]', en: '[Instructions carried over from the previous chat]' },",
      "  dropped: {",
      "    ko: (n: number) => /* i18n-keep: 사용자 입력 칸에 들어가는 초안 글 */ `(문맥 길이 때문에 지시 ${n}줄을 싣지 못했습니다. 이전 대화에서 확인해 필요하면 직접 붙여 넣으세요.)`,",
      "    en: (n: number) => `(${n} instruction line${n === 1 ? '' : 's'} could not fit in the context. Check the previous chat and paste them if needed.)`,",
      "  },",
      "  attach: { ko: /* i18n-keep: 사용자 입력 칸에 들어가는 초안 글 */ '(이전 요청의 첨부는 옮기지 않았습니다. 필요하면 다시 붙이세요.)', en: '(Attachments of the previous request were not carried over. Attach them again if needed.)' },",
      "  request: { ko: /* i18n-keep: 사용자 입력 칸에 들어가는 초안 글 */ '[다시 보낼 요청]', en: '[Request to resend]' },",
      "};",
      ""
    ]
  ],
  [
    21,
    [
      "const tokensOf = (text: string): number => Math.ceil(text.length / 2);"
    ]
  ],
  [
    24,
    [
      "export function handoffBudget(engine: string, context: number | undefined, userCompact?: number): number {",
      "  if (!context) return 0;",
      "  const limit = engineCompactAt(engine, context);",
      "  const compact = userCompact ? Math.min(userCompact, limit) : limit;",
      "  const base = baseLoadTokens(context);",
      "  return Math.max(0, Math.min(Math.floor(context * 0.25), Math.floor((compact - base) / 2), context - localLimits(context).output - base));",
      "}",
      ""
    ]
  ],
  [
    33,
    [
      "function keptLines(turns: Turn[], budget: number): { lines: string[]; dropped: number } {",
      "  const picked: string[] = [];",
      "  let dropped = 0;",
      "  let used = 0;",
      "  const seen = new Set<string>();",
      "  for (const turn of [...dropImported(turns).handed].reverse()) {",
      "    const lines = turnUserText(turn).split('\\n').map(line => line.trim()).filter(line => line && RETAIN.test(line));",
      "    for (const line of lines.reverse()) {",
      "      if (seen.has(line)) continue;",
      "      seen.add(line);",
      "      const cost = tokensOf(line);",
      "      if (line.length > RETAIN_LINE_CHARS || used + cost > budget) { dropped += 1; continue; }",
      "      picked.unshift(line);",
      "      used += cost;",
      "    }",
      "  }",
      "  return { lines: picked, dropped };",
      "}",
      "",
      "export interface LocalHandoffDeps {",
      "  session(id: string): Session | undefined;",
      "  account(id: string): EngineAccount | undefined;",
      "  textLanguageOf(session: Session): InstructionLanguage;",
      "  /** 사용자 자동 압축 기준 토큰(없으면 undefined). */",
      "  autoCompact(): number | undefined;",
      "}"
    ]
  ],
  [
    60,
    [
      "export async function localHandoffDraft(sessionId: string, turnId: string, deps: LocalHandoffDeps): Promise<LocalHandoffDraft> {",
      "  const session = deps.session(sessionId);",
      "  const index = session ? session.turns.findIndex(turn => turn.id === turnId) : -1;",
      "  const turn = session && index >= 0 ? session.turns[index] : undefined;",
      "  if (!session || !turn) return { ok: false, reason: 'turn-missing' };",
      "  if (turn.failureCause !== 'local-input' || index !== session.turns.length - 1) return { ok: false, reason: 'not-local-input' };",
      "  const account = turn.execution?.account ? deps.account(turn.execution.account.id) : undefined;",
      "  const link = account?.provider;",
      "  const picked = turn.execution?.model;",
      "  // 실행이 기록한 모델(Grok 은 해시 id)을 연결에 저장된 이름으로 되돌리고, 이제 연결에 없으면 대상이 사라진 것이다.",
      "  const model = picked ? link?.models.find(name => name === picked || grokModelId(name) === picked) : undefined;",
      "  if (!account || !link || link.kind !== 'local' || !link.baseUrl || !model) return { ok: false, reason: 'target-missing' };",
      "  const context = await readCachedContext(link.baseUrl, model);",
      "  const { lines, dropped } = context ? keptLines(session.turns.slice(0, index), handoffBudget(turn.execution!.engine, context, deps.autoCompact())) : { lines: [], dropped: 0 };",
      "  const language = deps.textLanguageOf(session);",
      "  const request = turnUserText(turn);",
      "  const attach = turn.attachments?.length ? [engineText(TEXT.attach, language)] : [];",
      "  const parts = lines.length || dropped",
      "    ? [engineText(TEXT.head, language), ...lines.map(line => `- ${line}`), ...(dropped ? [engineText(TEXT.dropped, language)(dropped)] : []), '', engineText(TEXT.request, language), request, ...attach]",
      "    : [request, ...attach];",
      "  return { ok: true, text: parts.join('\\n'), dropped, engine: turn.execution!.engine, accountId: account.id, model };",
      "}"
    ]
  ]
];

const exact = pins.map(([first, expected]) => expected.map((line, i) => {
  assert.equal(lines[first + i - 1], line, path + ':' + (first + i));
  return lines[first + i - 1];
}).join('\n')).join('\n');

const body = exact.replace(/export interface LocalHandoffDeps \{[^}]*\}/, '')
  .replaceAll('export ', '')
  .replace(': { lines: string[]; dropped: number }', '')
  .replace('userCompact?', 'userCompact')
  .replace(/: (?:number \| undefined|number|string\[\]|string|Turn\[\]|LocalHandoffDeps|Promise<LocalHandoffDraft>)/g, '')
  .replace('new Set<string>()', 'new Set()')
  .replaceAll('execution!', 'execution');

let limit, base, output;
const oracle = new Function(
  'engineCompactAt', 'baseLoadTokens', 'localLimits', 'dropImported', 'turnUserText',
  'RETAIN', 'RETAIN_LINE_CHARS', 'grokModelId', 'readCachedContext', 'engineText',
  body + '\nreturn { tokensOf, handoffBudget, keptLines, localHandoffDraft };'
)(
  () => limit, () => base, () => ({ output }), turns => ({ handed: turns }), turn => turn.text,
  /./su, 500, name => name, async () => 4e12, (message, language) => message[language],
);

const cases = [];
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';
function add(op, label, args, expected) {
  cases.push({ label: op + '/' + label, input: [op, ...args].join(' '), expected: String(expected) });
}
function tokens(label, text) {
  add('tokens', label, [hex(text)], oracle.tokensOf(text));
}
function budget(label, context, userCompact, engineLimit, baseLoad, outputLimit) {
  [limit, base, output] = [engineLimit, baseLoad, outputLimit];
  add('budget', label, [context, userCompact, limit, base, output],
    oracle.handoffBudget('local', context || undefined, userCompact || undefined));
}
async function selection(label, input, cap, request, lang, attach, op) {
  assert.ok(input.every(line => line === line.trim() && !line.includes('\n')));
  const text = input.join('\n');
  assert.ok(Buffer.byteLength(text) <= 262144 && input.length <= 262144);
  assert.ok(Buffer.byteLength(request) <= 1048576 && cap >= 0 && cap <= 1e12);
  // Exercise newest-first order both within and across turns.
  const middle = Math.floor(input.length / 2);
  const prior = [input.slice(0, middle), input.slice(middle)].map(rows => ({ text: rows.join('\n') }));
  const kept = oracle.keptLines(prior, cap);
  if (op !== 'draft') {
    // The oracle retains the newest occurrence, whose UTF-8 offsets overwrite older ones.
    const locations = new Map();
    let offset = 0;
    for (const line of input) {
      const end = offset + Buffer.byteLength(line);
      locations.set(line, [offset, end]);
      offset = end + 1;
    }
    add('kept', label, [hex(text), cap], [kept.dropped, ...kept.lines.flatMap(line => locations.get(line))]);
  }
  if (op !== 'kept') {
    // These host answers make the pinned budget function return cap.
    [limit, base, output] = [cap * 2, 0, 0];
    const failed = { id: 'failed', text: request, failureCause: 'local-input',
      execution: { engine: 'local', model: 'model', account: { id: 'local' } },
      attachments: attach ? [{}] : [] };
    const result = await oracle.localHandoffDraft('session', failed.id, {
      session: () => ({ turns: [...prior, failed] }),
      account: () => ({ id: 'local', provider: { kind: 'local', baseUrl: 'fake', models: ['model'] } }),
      autoCompact: () => undefined,
      textLanguageOf: () => lang === 0 ? 'ko' : 'en',
    });
    assert.equal(result.ok, true);
    assert.equal(result.dropped, kept.dropped);
    add('draft', label, [hex(text), cap, hex(request), lang, Number(attach)], hex(result.text));
  }
}

for (const [i, text] of ['', 'a', 'abc', '😀a', '한é😀', 'a\0\n한', 'x'.repeat(1048576)].entries()) {
  tokens('edge/' + i, text);
}
for (const [i, args] of [
  [0, 10, 20, 1, 1], [100, 0, 19, 4, 1], [100, 100, 19, 4, 1],
  [100, 9, 19, 4, 1], [101, 0, 500, 4, 1], [100, 0, 100, 4, 95],
  [100, 0, 100, 4, 97], [100, 0, 5, 5, 0], [1e12, 0, 1e12, 1, 2],
].entries()) budget('edge/' + i, ...args);

for (const args of [
  ['empty', [], 0, '', 0, false],
  ['empty-lines', ['', '', 'x', '', 'y', ''], 2, '요청', 0, true],
  ['request-only', [], 0, '', 1, true],
  ['exact-limit', ['x'.repeat(500)], 250, '', 1, false],
  ['over-limit', ['x'.repeat(501)], 1e12, '', 1, false],
  ['utf16-limit', ['😀'.repeat(250), '😀'.repeat(250) + '한'], 250, '한', 0, false],
  ['duplicates', ['한', '😀', '한', 'z', '😀'], 3, '', 1, true],
  ['newest-first', ['old', '新', 'new'], 3, 'x\r\n\0', 0, false],
  ['one-drop', ['one', 'x'], 1, '', 1, true],
  ['many-drops', ['a', 'b', 'a'], 0, 'retry', 1, false],
  ['skip-expensive', ['a', 'expensive'], 1, 'retry', 0, false],
  ['max-bytes', ['a'.repeat(262144)], 1e12, 'q'.repeat(1048576), 1, true],
  ['max-lines', Array(262144).fill(''), 0, '', 0, false],
]) await selection(...args);

const count = Number(values.random);
const seed = Number(values.seed);
assert.ok(Number.isSafeInteger(count) && count >= 0 && Number.isSafeInteger(seed));
let state = seed >>> 0;
function pick(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return Math.floor(state / 2 ** 32 * n);
}
const alphabet = ['a', 'é', '한', '😀', '中', '\0'];
const randomText = length => Array.from({ length }, () => alphabet[pick(alphabet.length)]).join('');
for (let i = 0; i < count; i++) {
  const label = 'random/' + i;
  const op = i % 4;
  if (op === 0) tokens(label, randomText(pick(300)));
  else if (op === 1) {
    const scale = pick(2) ? 1e12 : 1000;
    budget(label, pick(scale), pick(2) ? pick(scale) : 0, pick(scale), pick(scale), pick(scale));
  } else {
    const pool = Array.from({ length: 8 }, () => randomText(pick(530)));
    const input = Array.from({ length: pick(25) }, () => pool[pick(pool.length)]);
    const request = [randomText(pick(40)), randomText(pick(10))].join('\n');
    await selection(label, input, pick(1200), request, pick(2), Boolean(pick(2)), op === 2 ? 'kept' : 'draft');
  }
}
process.stdout.write(JSON.stringify(cases) + '\n');
