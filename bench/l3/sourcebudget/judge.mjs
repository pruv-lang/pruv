// Compare the checked Lair cuts, using Intl only to render returned note operands.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [mode, work, copy, seedArg, countArg] = process.argv.slice(2);

if (mode === 'render') {
  const format = new Intl.NumberFormat('en-US');
  const readNumber = hex => {
    assert.match(hex, /^[a-f0-9]{16}$/);
    return Buffer.from(hex, 'hex').readDoubleBE();
  };
  const readTag = tag => {
    assert.ok(tag === 'U' || tag === 'K', tag);
    return tag === 'K';
  };
  for (const line of readFileSync(0, 'utf8').trimEnd().split('\n')) {
    const [bits, known, noteTag, noteRoom, noteChars, wireTag, wireRoom, wireChars, ...tail] = line.split(' ');
    assert.ok(known === '0' || known === '1');
    assert.equal(tail.length, 0);
    assert.ok(noteTag === 'K' || (noteRoom === '-' && noteChars === '-'));
    assert.ok(wireTag === 'K' || (wireRoom === '-' && wireChars === '-'));
    const note = readTag(noteTag)
      ? `문맥 여유 ${format.format(readNumber(noteRoom))}토큰 안에서 최대 ${format.format(readNumber(noteChars))}자까지 넣었어`
      : '문맥 한도를 확인하지 못해 보수적으로 넣었어';
    const noteI18n = readTag(wireTag)
      ? { key: 'wireDocs.evidence.budgetKnown', args: { room: readNumber(wireRoom), chars: readNumber(wireChars) } }
      : { key: 'wireDocs.evidence.budgetUnknown' };
    console.log(JSON.stringify({ chars: readNumber(bits), known: known === '1', note, noteI18n }));
  }
} else {
  assert.equal(mode, 'generate');
  generate();
}

function generate() {
  const pin = 'fc7754176';
  function source(path, hash) {
    const blob = copy
      ? readFileSync(join(copy, path))
      : execFileSync('git', ['-C', process.env.LAIR_REPO ?? join(process.env.HOME, 'Projects/lair'), 'show', `${pin}:${path}`]);
    assert.equal(createHash('sha256').update(blob).digest('hex'), hash, path);
    return (first, last) => blob.toString('utf8').split('\n').slice(first - 1, last).join('\n');
  }
  const slice = source('src/backend/source-budget.ts', '878a72f1ebbbf0c9655bc52643deefcbfe4345fd17046d5568d76fa35489d6d7');
  const records = source('src/logic/records.ts', 'e5e4e250ff433a841f6ca8581deeb3a6df967c9820c94909801697362de90b35');
  const wire = source('src/shared/i18n/wire.ts', '22c11805f4389ccf19c39683332e55212c1fd8f6bee85bdce210b4204ba2a3ad');
  const budget = slice(11, 22);
  const threadSlot = records(7, 9);
  const compile = (calc = budget, slot = threadSlot) => {
    const cut = [wire(31, 34), slice(7, 8), slot, calc].join('\n').replaceAll('export ', '');
    return new Function(`${stripTypeScriptTypes(cut)}\nreturn sourceBudget;`)();
  };
  const oracle = compile();

  const turn = (max, tokens, engine = 'codex', accountId) => ({
    context: { max, tokens }, execution: { engine, account: accountId === undefined ? undefined : { id: accountId } },
  });
  const bound = { codex: { threadId: 'thread-a' } };
  const known = turn(100, 5);
  const fixture = (label, prior, engineThreads = bound, slot = 'codex', temporary = false) =>
    ({ label, prior, session: { temporary, engineThreads }, slot });
  const fixed = [
    { label: 'missing-engine-threads', prior: [known], session: {}, slot: 'codex' },
    fixture('missing-slot', [known], { claude: { threadId: 'other' } }),
    fixture('missing-thread-id', [known], { codex: {} }),
    fixture('empty-thread-id', [known], { codex: { threadId: '' } }),
    fixture('temporary-with-bound-thread', [known], bound, 'codex', true),
    fixture('empty-history', []),
    fixture('interleaved-engine-and-accounts', [
      turn(1000, 0, 'codex', 'a'), turn(2000, 0, 'codex', 'b'), turn(3000, 0, 'codex', 'a'),
      turn(4000, 0, 'claude', 'a'), turn(5000, 0, 'codex', 'b'),
    ], { 'codex:a': { threadId: 'bound' } }, 'codex:a'),
    fixture('newest-context-missing', [known, { execution: { engine: 'codex' } }]),
    fixture('newest-execution-missing', [known, { context: { max: 1000, tokens: 0 } }]),
    fixture('newest-context-invalid', [known, turn(0, 0)]),
    fixture('zero-max', [turn(0, 0)]),
    fixture('negative-max', [turn(-5, 0)]),
    fixture('negative-tokens', [turn(100, -1)]),
    fixture('overfull', [turn(100, 200)]),
    fixture('just-below-zero', [turn(100, 75.125)]),
    fixture('zero', [turn(100, 75)]),
    fixture('just-above-zero', [turn(100, 74.875)]),
    fixture('one', [turn(100, 74)]),
    fixture('just-below-cap', [turn(120000, 10000.125)]),
    fixture('cap', [turn(120000, 10000)]),
    fixture('just-above-cap', [turn(120000, 9999.875)]),
    fixture('uncapped-comma-grouped-room', [turn(400000, 1234.5)]),
    fixture('fractional-reserve', [turn(5.5, 0.25)]),
    fixture('empty-account-bare-engine', [turn(100, 5, 'codex', '')]),
    fixture('missing-account-id-bare-engine', [{
      context: known.context, execution: { engine: 'codex', account: {} },
    }]),
    fixture('large-finite-room', [turn(Number.MAX_VALUE, 0)]),
    fixture('subnormal-positive-max', [turn(Number.MIN_VALUE, -0)]),
    fixture('signed-zero-max', [turn(-0, 0)]),
    fixture('oldest-of-64', [known, ...Array.from({ length: 63 }, () => turn(100, 5, 'codex', 'other'))]),
  ];
  let state = Number(seedArg) >>> 0;
  function rand(n) {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return (state >>> 8) % n;
  }
  const take = xs => xs[rand(xs.length)];
  const engines = ['codex', 'claude', 'grok'];
  const accounts = [undefined, '', 'a', 'b', '계정'];
  const slots = engines.flatMap(engine => [engine, ...accounts.slice(2).map(id => engine + ':' + id)]);
  const numeric = [Number.MIN_VALUE, Number.MIN_VALUE * 7, Number.MAX_VALUE, -0, 0, -1, 1, 5.5, 100, 120000];
  function number() {
    if (rand(5) === 0) return take(numeric);
    if (rand(6) === 0) return (rand(200000) - 100000) / 8 * 2 ** (rand(1801) - 900);
    return (rand(1500000) - 1000) / 8;
  }
  function generated(index) {
    const slot = take(slots);
    const nearBoundary = take([0, 1, 80000, 80001]) + (rand(5) - 2) / 8;
    const max = 160000 + rand(64) / 8;
    const prior = Array.from({ length: rand(9) }, () => {
      const [engine, account] = rand(3) ? slot.split(':') : [take(engines), take(accounts)];
      const item = rand(3) ? turn(number(), number(), engine, account) : turn(max, max * 0.75 - nearBoundary, engine, account);
      if (rand(5) === 0) delete item.execution;
      if (rand(5) === 0) delete item.context;
      return item;
    });
    const entries = Object.fromEntries(slots.filter(() => rand(3) === 0).map(key =>
      [key, { threadId: take(['', undefined, 'thread-a', '대화']) }]));
    if (rand(5)) entries[slot] = { threadId: 'thread-b' };
    const result = fixture(`seed-${index}`, prior, entries, slot, rand(13) === 0);
    if (rand(19) === 0) delete result.session.engineThreads;
    return result;
  }

  const value = s => 'x' + Buffer.from(s).toString('hex');
  const opt = s => s === undefined ? '-' : value(s);
  function bits(n) {
    assert.ok(Number.isFinite(n), `non-finite fixture number ${n}`);
    const bytes = Buffer.alloc(8);
    bytes.writeDoubleBE(n);
    return bytes.toString('hex');
  }
  const pack = (xs, encode) => [xs.length, ...xs.flatMap(encode)];
  const input = ({ session, slot, prior }) => [
    Number(Boolean(session.temporary)), value(slot),
    ...pack(Object.entries(session.engineThreads ?? {}), ([key, thread]) => [value(key), opt(thread.threadId)]),
    ...pack(prior, ({ context, execution }) => [
      ...(context === undefined ? ['-'] : [bits(context.max), bits(context.tokens)]),
      ...(execution === undefined ? ['-'] : [value(execution.engine), opt(execution.account?.id)]),
    ]),
  ].join(' ');
  const result = (api, c) => JSON.stringify(api(c.session, c.slot, c.prior));
  function patch(src, old, replacement) {
    assert.equal(src.split(old).length, 2, old);
    return src.replace(old, replacement);
  }
  const mutants = [
    ['oldest_context', patch(budget, '[...prior].reverse().find', 'prior.find')],
    ['skip_invalid_newest', patch(budget, 'item.context && item.execution', 'item.context && item.context.max > 0 && item.context.tokens >= 0 && item.execution')],
    ['engine_only', patch(budget, "threadSlot(item.execution.engine, item.execution.account?.id) === slot", "item.execution.engine === slot.split(':')[0]")],
    ['ignore_temporary', patch(budget, 'session.temporary || ', '')],
    ['floor_reserve_early', patch(budget, 'context.max * 0.25', 'Math.floor(context.max * 0.25)')],
    ['cap_note_room', patch(budget, "Math.max(0, room).toLocaleString('en-US')", "chars.toLocaleString('en-US')")],
    ['known_zero_unknown', patch(budget, 'return { chars, known: true', 'return { chars, known: chars > 0')],
    ['omit_wire_arg', patch(budget, '{ room: Math.max(0, room), chars })', '{ room: Math.max(0, room) })')],
  ];
  for (const [name, changed] of mutants) {
    const mutant = compile(changed);
    const killers = fixed.filter(c => result(oracle, c) !== result(mutant, c)).map(c => c.label);
    assert.ok(killers.length, `surviving mutant: ${name}`);
    console.log(`mutant ${name}: ${killers.join(', ')}`);
  }
  const cases = [...fixed, ...Array.from({ length: Number(countArg) }, (_, index) => generated(index))];
  const write = (filename, lines) => writeFileSync(join(work, filename), lines.join('\n') + '\n');
  write('cases.txt', cases.map(input));
  write('expected.txt', cases.map(c => result(oracle, c)));
  write('labels.txt', cases.map(c => c.label));
  console.log(`oracle: ${fixed.length} fixed + ${Number(countArg)} seeded (seed ${seedArg}), 3 source hashes`);
}
