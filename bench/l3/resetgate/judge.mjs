import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [lair, seed, count, runner, lane] = process.argv.slice(2);

// Exact 417befa1 source lines of src/backend/requests/reset-credit.ts (createResetCredit up to the end of consume).
const excerpts = [
  ["src/backend/requests/reset-credit.ts", 30, [
    "export function createResetCredit(deps: ResetCreditDeps) {",
    "  /** \ubcf4\ub0b4\ub294 \uc911\uc778 \uacc4\uc815(\uc5d4\uc9c4:\uacc4\uc815). \ub2e4\uc2dc \uc77d\uae30\uac00 \ub05d\ub0a0 \ub54c\uae4c\uc9c0 \uc954\ub2e4. */",
    "  const inFlight = new Set<string>();",
    "  const controllers = new Set<AbortController>();",
    "  const result = (outcome: ResetCreditOutcome, limitsRead?: boolean): ResetCreditResult => (limitsRead === undefined ? { outcome } : { outcome, limitsRead });",
    "",
    "  return {",
    "    /**",
    "     * \ucd08\uae30\ud654\uad8c \ud558\ub098\ub97c \uc4f4\ub2e4. \uc9c0\uc6d0\ud558\uc9c0 \uc54a\uc73c\uba74 unsupported, \uc9c0\uae08 \ubabb \uc4f0\uba74 unavailable, \uac19\uc740 \uacc4\uc815\uc774 \ubcf4\ub0b4\ub294 \uc911\uc774\uba74 busy \uc774\uace0 \uc14b \ub2e4 \ubcf4\ub0b4\uc9c0 \uc54a\ub294\ub2e4.",
    "     * \uadf8 \uacc4\uc815\uc758 \ucd08\uae30\ud654\uad8c \uac1c\uc218\ub97c \ubaa8\ub974\uba74(\uc0ac\uc6a9 \ub4a4 \ub2e4\uc2dc \uc77d\uae30\uac00 \uc2e4\ud328\ud574 \uc9c0\uc6cc\uc9c4 \uacbd\uc6b0 \ud3ec\ud568) unavailable, 0 \uac1c\uba74 noCredit \ub85c \ubcf4\ub0b4\uc9c0 \uc54a\uace0 \ub3cc\ub824\uc900\ub2e4.",
    "     * \uc774 \uac1c\uc218 \uac80\uc0ac\ub294 unsupported \ud310\uc815 \ub4a4, busy \uac80\uc0ac \uc55e\uc774\ub2e4. \uadf8\ub798\uc11c \uac1c\uc218\ub97c \ubaa8\ub974\ub294 \ucc44\ub85c \uc5f4\uc5b4 \ub454 \uc2b9\uc778 \uce74\ub4dc\ub3c4 \ubcf4\ub0b4\uc9c0 \ubabb\ud55c\ub2e4.",
    "     * \ubcf4\ub0b8 \ub4a4 \ub358\uc9c0\uba74(\uc2dc\uac04 \ucd08\uacfc\u00b7\ub04a\uae40 \ud3ec\ud568) \uc4f4 \uac83\uc73c\ub85c \ub2e8\uc815\ud558\uc9c0 \uc54a\uace0 unknown \uc774\ub2e4. \uc2dc\ub3c4\ub9c8\ub2e4 \uc0c8 \ud0a4\ub97c \uc4f0\uace0 \uc790\ub3d9 \uc7ac\uc2dc\ub3c4\ub294 \uc5c6\ub2e4.",
    "     * \ubcf4\ub0b8 \ub4a4 \ub2e4\uc2dc \uc77d\uc5b4 \uac1c\uc218\ub97c \ubc1b\uc558\uc73c\uba74 limitsRead \uac00 \ucc38\uc774\ub2e4(\ubabb \ubc1b\uc558\uc73c\uba74 \uac70\uc9d3, \ubcf4\ub0b4\uc9c0 \uc54a\uc740 \uacb0\uacfc\uc5d0\ub294 \uc5c6\ub2e4).",
    "     */",
    "    async consume(engine: EngineId, account: 'default' | string): Promise<ResetCreditResult> {",
    "      const send = deps.consumer(engine);",
    "      if (!send) return result('unsupported');",
    "      let ref: AccountRef | undefined;",
    "      let blocked = false;",
    "      if (account === 'default') {",
    "        const kind = deps.defaultKind(engine);",
    "        if (kind === 'api-key' || kind === 'bedrock') return result('unsupported');",
    "        blocked = deps.engineLoginRemoved(engine);",
    "      } else {",
    "        const found = deps.accountById(account);",
    "        if (!found || found.engine !== engine) return result('unavailable');",
    "        if (found.provider || found.providerInvalid) return result('unsupported');",
    "        blocked = Boolean(deps.accountAuthBlocked(account));",
    "        ref = deps.accountRef(found);",
    "      }",
    "      if (blocked || deps.closing() || deps.engineLocked(engine)) return result('unavailable');",
    "      const count = deps.resetCreditCount(engine, account);",
    "      if (count === undefined) return result('unavailable');",
    "      if (count <= 0) return result('noCredit');",
    "      // \ud655\uc778\uacfc \ucd94\uac00\ub294 \uccab await \uc804\uc5d0 \ub3d9\uae30\ub85c \ud55c\ub2e4(\ub450 \ubc88 \ub20c\ub7ec\ub3c4 \ud55c \ubc88\ub9cc \ubcf4\ub0b8\ub2e4).",
    "      const slot = `${engine}:${account}`;",
    "      if (inFlight.has(slot)) return result('busy');",
    "      inFlight.add(slot);",
    "      const controller = new AbortController();",
    "      controllers.add(controller);",
    "      try {",
    "        let outcome: ResetCreditOutcome;",
    "        try { outcome = await send(randomUUID(), controller.signal, ref); } catch { outcome = 'unknown'; }",
    "        if (outcome === 'unsupported') return result(outcome);",
    "        let limitsRead = false;",
    "        if (!deps.closing()) {",
    "          try { await deps.reread(engine, account); } catch { /* \ub2e4\uc2dc \uc77d\uae30 \uc2e4\ud328\ub294 \uc0ac\uc6a9 \uacb0\uacfc\ub97c \ubc14\uafb8\uc9c0 \uc54a\ub294\ub2e4. */ }",
    "          // \ub2e4\uc2dc \uc77d\uae30\uac00 \uc131\uacf5\ud558\uba74 \uac1c\uc218\uac00 \ub2e4\uc2dc \ucc44\uc6cc\uc9c4\ub2e4. \uc9c0\uc6cc\uc9c4 \ucc44\uba74 \uc77d\uc9c0 \ubabb\ud55c \uac83\uc774\ub2e4.",
    "          limitsRead = deps.resetCreditCount(engine, account) !== undefined;",
    "        }",
    "        return result(outcome, limitsRead);",
    "      } finally {",
    "        controllers.delete(controller);",
    "        inFlight.delete(slot);",
    "      }",
    "    },",
  ]],
];

const sourceLines = new Map();
const text = excerpts.map(([file, first, lines]) => {
  if (!sourceLines.has(file)) sourceLines.set(file, readFileSync(join(lair, file), 'utf8').split(/\r?\n/));
  lines.forEach((line, i) => assert.equal(sourceLines.get(file)[first + i - 1], line, file + ':' + (first + i)));
  return lines.join('\n');
}).join('\n');
// The excerpt ends at the end of consume; close the returned object and function around it.
const createResetCredit = new Function('randomUUID',
  stripTypeScriptTypes(text.replace(/^export /gm, '') + '\n  };\n}', { mode: 'strip' }) + '\nreturn createResetCredit;')(() => 'key');

const outcomes = ['reset', 'nothingToReset', 'noCredit', 'alreadyRedeemed', 'unknown', 'unsupported', 'busy', 'unavailable'];
const cases = [];
function add(label, input, expected, decode) { cases.push({ label, input, expected, decode }); }
const row = (...values) => values.map(v => typeof v === 'boolean' ? Number(v) : v).join('\t');

// KD-1: the host passes the count as an integer. NaN, a positive fraction and Infinity are "> 0" (`count <= 0` is
// false for NaN), a negative fraction and -Infinity are "<= 0".
const hostCount = n => Number.isInteger(n) ? n : (n <= 0 || n < 0 ? -1 : 1);
const counts = [-5, -1, -0, 0, 1, 2, 9, 0.5, -0.5, NaN, Infinity, -Infinity];
const kinds = [undefined, 'api-key', 'bedrock'];

async function gate(f) {
  let sent = 0;
  let release;
  const first = new Promise(resolve => { release = resolve; });
  let calls = 0;
  const deps = {
    consumer: () => f.hasSender ? async () => {
      sent++;
      return calls++ === 0 && f.busy ? first.then(() => 'reset') : 'reset';
    } : undefined,
    defaultKind: () => kinds[f.kind],
    engineLoginRemoved: () => f.blocked,
    engineLocked: () => f.locked,
    accountById: () => f.found ? { engine: f.engineOk ? 'codex' : 'claude', provider: f.provider ? 'p' : undefined, providerInvalid: f.invalid } : undefined,
    accountRef: () => ({}),
    accountAuthBlocked: () => f.blocked ? 'blocked' : undefined,
    closing: () => f.closing,
    reread: async () => undefined,
    resetCreditCount: () => f.known ? f.count : undefined,
  };
  const account = f.isDefault ? 'default' : 'acc';
  const { consume } = createResetCredit(deps);
  let firstCall;
  if (f.busy) firstCall = consume('codex', account);
  const before = sent;
  const result = await consume('codex', account);
  release();
  if (firstCall) await firstCall;
  // The second call reaches the send only when the gate says -1; busy is the first call holding the slot.
  if (sent > before) return -1;
  return outcomes.indexOf(result.outcome);
}

let n = 0;
for (const hasSender of [false, true]) for (const isDefault of [false, true]) for (const kind of [0, 1, 2]) {
  if (!isDefault && kind) continue;
  for (const found of [false, true]) for (const engineOk of [false, true]) for (const provider of [false, true]) for (const invalid of [false, true]) {
    if (isDefault && (found || engineOk || provider || invalid)) continue;
    if (!found && (engineOk || provider || invalid)) continue;
    for (const blocked of [false, true]) for (const closing of [false, true]) for (const locked of [false, true]) {
      for (const known of [false, true]) for (const rawCount of known ? counts : [1]) for (const busy of [false, true]) {
        const f = { hasSender, isDefault, kind, found, engineOk, provider, invalid, blocked, closing, locked, known, count: rawCount, busy };
        n++;
        add('gate', row('G', hasSender, isDefault, kind, found, engineOk, provider, invalid, blocked, closing, locked, known,
          hostCount(rawCount), busy), await gate(f), Number);
      }
    }
  }
}

// After the send: the send's outcome (or a throw), the second closing() and the count after the reread.
async function afterSend(threw, outcome, closing, known) {
  let closings = 0;
  let counts = 0;
  const deps = {
    consumer: () => async () => { if (threw) throw new Error('boom'); return outcomes[outcome]; },
    defaultKind: () => undefined, engineLoginRemoved: () => false, engineLocked: () => false,
    accountById: () => undefined, accountRef: () => ({}), accountAuthBlocked: () => undefined,
    closing: () => closings++ === 0 ? false : closing,
    reread: async () => { if (outcome === 3) throw new Error('reread failed'); },
    resetCreditCount: () => counts++ === 0 ? 1 : known ? 1 : undefined,
  };
  const result = await createResetCredit(deps).consume('codex', 'default');
  return outcomes.indexOf(result.outcome) * 3 + (result.limitsRead === undefined ? 0 : result.limitsRead ? 2 : 1);
}
for (const threw of [false, true]) for (let outcome = 0; outcome < 8; outcome++) for (const closing of [false, true]) for (const known of [false, true]) {
  add('after_send', row('A', threw, outcome, closing, known), await afterSend(threw, outcome, closing, known), Number);
  // `closing` is the app flag after the send: a true value skips the reread.
  if (outcome === 0) add('limits_read', row('L', closing, known), (await afterSend(false, 0, closing, known)) % 3 === 2, a => a === 'true');
}

let state = Number(seed) >>> 0;
function pick(values) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return values[(state >>> 8) % values.length];
}
for (let i = 0; i < Number(count); i++) {
  const isDefault = pick([false, true]);
  const f = { hasSender: pick([true, true, true, false]), isDefault, kind: isDefault ? pick([0, 0, 1, 2]) : 0,
    found: !isDefault && pick([true, true, false]), engineOk: false, provider: false, invalid: false,
    blocked: pick([false, false, true]), closing: pick([false, false, true]), locked: pick([false, false, true]),
    known: pick([true, true, false]), count: pick(counts), busy: pick([false, false, true]) };
  if (f.found) Object.assign(f, { engineOk: pick([true, true, false]), provider: pick([false, false, true]), invalid: pick([false, false, true]) });
  add('gate random', row('G', f.hasSender, f.isDefault, f.kind, f.found, f.engineOk, f.provider, f.invalid, f.blocked, f.closing,
    f.locked, f.known, f.known ? hostCount(f.count) : 1, f.busy), await gate(f), Number);
}

if (!runner) {
  console.log(cases.length + ' fixtures generated from pinned Lair excerpts');
} else {
  assert.ok(lane === 'hand' || lane === 'pruv');
  const run = spawnSync(runner, ['cases'], {
    input: cases.map(c => c.input).join('\n') + '\n', encoding: 'utf8', maxBuffer: 256 * 1024 * 1024,
  });
  if (run.error) throw run.error;
  if (run.status !== 0) throw Error(run.stderr || 'runner failed');
  const lines = run.stdout.trimEnd().split('\n');
  assert.equal(lines.length, cases.length);
  let differences = 0;
  for (const [i, fixture] of cases.entries()) {
    const fields = lines[i].split('|');
    assert.equal(fields.length, 2);
    try {
      assert.deepStrictEqual(fixture.decode(fields[lane === 'hand' ? 0 : 1]), fixture.expected);
    } catch (e) {
      if (differences++ < 12) console.error(i, fixture.label, fields, e.message.slice(0, 350));
    }
  }
  console.log(lane + ': ' + cases.length + ' fixtures, ' + differences + ' unexplained differences');
  process.exitCode = differences ? 1 : 0;
}
