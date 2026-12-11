// Execute the pinned Lair decisions against the same host observations as both compiled lanes.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { runInNewContext } from 'node:vm';

const ORACLE = 'fc77541762ba81e87b48a98e6652b2d1523e753c';
const hashes = new Map([
  ['src/backend/worker-limit.ts', '8dd7e5df70126e5ea430146b1a1b3d1d6145cb685ef48798495689cb4e55566b'],
  ['src/backend/delegation/worker-account.ts', 'a51108d92a1e402801ed564bbeeb0c8da26265eeeffeecc98f4753adffce6ad4'],
  ['src/backend/requests/common.ts', '087ed24574e6e90557854ef9f787ff1b265e870adafcf084cde008727621e888'],
  ['src/shared/contracts.ts', 'b67d829ddb756ae1d0b05cae1476e3d5e69544ff4968b2a161d836a138f2388d'],
  ['src/shared/i18n/core.ts', '10d0125d7a524e699201402cdbf9dac6cf88924d3a93ce4b1c57fa4d5237cda3'],
  ['src/shared/i18n/wire.ts', '22c11805f4389ccf19c39683332e55212c1fd8f6bee85bdce210b4204ba2a3ad'],
  ['src/shared/i18n/wire-work.ts', '1b77778446f9ec22967753e7d62b19bae0a3f58af7c403f29d2a5ea3608188cc'],
  ['src/shared/i18n/wire-engine.ts', 'f8a71808024ecd663302814fba9d3477ac78b5ec5ad42778e6091dfc063aed00'],
  ['src/logic/limit-now.ts', 'ae3c23350600a87c16f561bce6a3e6376a86478599f0e7fc80890e5bc4c728a0'],
]);

const bits = [0, 1];
const three = [0, 1, 2];
const balances = ['', '0', '12.5', '-1'];
const domains = {
  R: [three, three, three, bits, bits, bits],
  C: [bits, bits, bits, balances, bits, bits, bits, bits, balances, bits],
  E: [three, [0, 1, 2, 3], bits, bits],
  W: [bits, three, three, three, bits],
  A: [bits, bits, bits, bits, bits, three, bits, bits],
};

function buildCases(seed, count) {
  const cases = [];
  function add(kind, args) {
    cases.push([kind, ...args.map(value => value === '' ? '-' : value)].join(' '));
  }
  for (const [kind, columns] of Object.entries(domains)) {
    const tuples = columns.reduce(
      (prefixes, values) => prefixes.flatMap(prefix => values.map(value => [...prefix, value])),
      [[]],
    );
    for (const args of tuples) add(kind, args);
  }
  let state = (seed >>> 0) || 1;
  function next() {
    state ^= state << 13;
    state ^= state >>> 17;
    state ^= state << 5;
    return state >>> 0;
  }
  // Retain the original 320 draws on their own stream alongside new raw-account fixtures.
  for (let i = 0; i < 320; i++) add('A', domains.A.map(values => values[next() % values.length]));
  state = (seed >>> 0) || 1;
  const fixed = [];
  for (const engine of bits) {
    for (const found of bits) fixed.push([1, 0, found, 0, 0, 0, 0, 0, engine, 0, 0, 0, 0, 0, 0, 0]);
    fixed.push(
      [0, 1, 1, 1, 0, 0, 1, 0, engine, 0, 0, 0, 1, 1, 0, 0],
      [0, 0, 1, 1, 0, 0, 1, 0, engine, 0, 0, 0, 1, 1, 0, 0],
      [0, 0, 1, 1, 0, 0, 1, 0, engine, 0, 0, 1, 1, 1, 0, 0],
      [1, 0, 1, 1, 0, 3, 0, 0, engine, 0, 0, 0, 0, 0, 0, 0],
      [1, 0, 1, 1, 0, 3, 0, 1, engine, 0, 0, 1, 1, 1, 0, 0],
      [1, 0, 1, 1, 0, 4, 0, 0, engine, 0, 0, 0, 0, 0, 0, 0],
    );
    for (const detail of bits) {
      fixed.push([1, 0, 1, 1, 1, 1, 1, 0, engine, detail, detail, 0, 0, 0, 0, 0]);
      for (const unsupported of bits) {
        fixed.push([1, 0, 1, 1, 0, 2, 0, 0, engine, detail, detail, 0, 0, 0, unsupported, 0]);
      }
    }
    for (const credits of bits) {
      for (const useCredits of bits) {
        fixed.push([1, 0, 1, 1, 0, 0, 1, 0, engine, 0, 0, useCredits, 1, credits, 0, 0]);
      }
    }
    for (const pinned of bits) {
      for (const reply of [0, 1, 2, 3]) {
        fixed.push([1, 0, 1, 1, 0, 0, 0, pinned, engine, 0, 0, 0, 0, 0, 0, reply]);
      }
    }
  }
  for (const args of fixed) add('B', args);
  const columns = [...domains.A, bits, bits, bits, bits, bits, bits, bits, [0, 1, 2, 3]];
  columns[5] = [0, 1, 2, 3, 4];
  for (let i = 0; i < count; i++) {
    add('B', columns.map(values => values[next() % values.length]));
  }
  return cases;
}

function spec(kind, args) {
  switch (kind) {
    case 'R': {
      const [engine, error, failure, cause, usage, overload] = args;
      if (error === 0) return [0, 1, 2 * cause][failure];
      return error === 2 && engine !== 0 ? (usage || 2 * overload) : 0;
    }
    case 'C': {
      const [event, eh, eu, eb, ep, current, ch, cu, cb, cp] = args;
      const eventTuple = [eh, eu, ep ? eb : null];
      const currentTuple = [ch, cu, cp ? cb : null];
      return Number(event && (!current || eventTuple.some((value, i) => value !== currentTuple[i])));
    }
    case 'E': {
      const [state, status, reset, evidence] = args;
      if (status === 3) return 1 + reset;
      return status === 1 && (state === 1 || evidence) ? (state === 1 ? 3 : 4) : 0;
    }
    case 'W': {
      const [previous, state, engine, reason, windows] = args;
      if (!previous || reason !== 1) return 0;
      return windows ? 2 : Number(state !== 1 && engine !== 1);
    }
    default: throw new Error('unknown entry ' + kind);
  }
}

function loadLair(copy, stubs) {
  const files = new Map();
  for (const [file, hash] of hashes) {
    const raw = copy ? readFileSync(join(copy, file))
      : execFileSync('git', ['-C', '/Users/spica4345/Projects/lair', 'show', ORACLE + ':' + file]);
    assert.equal(createHash('sha256').update(raw).digest('hex'), hash, file);
    files.set(file, raw.toString('utf8').split('\n'));
  }
  const cut = (file, first, last = first) => files.get(file).slice(first - 1, last).join('\n');
  const wireFile = 'src/shared/i18n/wire.ts';
  const core = 'src/shared/i18n/core.ts';
  const work = 'src/shared/i18n/wire-work.ts';
  const engine = 'src/shared/i18n/wire-engine.ts';
  const source = [
    cut(core, 39, 54), cut(core, 98, 101), cut(core, 114, 133),
    'const ko = {', cut(work, 1822, 1824), cut(engine, 72), '};',
    'const en = {', cut(work, 4229, 4231), cut(engine, 739), '};',
    cut(wireFile, 24), cut(wireFile, 31, 34), cut(wireFile, 39, 46), cut(wireFile, 52, 144),
    cut(wireFile, 149, 173), cut(wireFile, 182, 184),
    cut('src/shared/contracts.ts', 472), cut('src/shared/contracts.ts', 474),
    cut('src/backend/requests/common.ts', 11),
    cut('src/logic/limit-now.ts', 10, 23), cut('src/logic/limit-now.ts', 47, 78),
    cut('src/backend/worker-limit.ts', 10, 43), cut('src/backend/worker-limit.ts', 49, 56),
    cut('src/backend/delegation/worker-account.ts', 24, 48),
  ].join('\n').replace(/^export /gm, '');
  return runInNewContext(stripTypeScriptTypes(source) + `
    ({ workerLimitReason, limitEventState, workerLimitState, resolveWorkerAccount,
       limitBlocksPicked, limitBlocksNoCredits, ENGINE_LABELS, wire, wireLocal });`, stubs);
}

const encode = value => value === undefined ? '~' : 'x' + Buffer.from(value).toString('hex');

function makeOracle(copy) {
  class EngineFailure extends Error {}
  class WorkerTimeoutError extends Error {}
  let textUsage, textOverload;
  const usage = () => textUsage ? 'usage-limit' : undefined;
  const cause = () => textOverload ? 'overloaded' : undefined;
  const engines = ['codex', 'grok', 'claude'];
  const resetTime = '2030-01-01T00:00:00Z';
  const priorReset = '2029-01-01T00:00:00Z';
  const now = Date.parse('2029-07-01T00:00:00Z');
  const liveWindow = { id: 'grok-free', usedPercent: 100, checkedAt: new Date(now).toISOString(), minutes: 1 };
  class FixtureDate extends Date { static now() { return now; } }
  const lair = loadLair(copy, {
    Error, Date: FixtureDate, EngineFailure, WorkerTimeoutError,
    claudeFailureKind: usage, claudeFailureCause: cause,
    grokFailureOf: usage, grokFailureCause: cause,
    mergeLimits: (previous, windows, full) => ({
      ...previous, windows: [...(previous?.windows ?? []), ...windows], merged: true, full,
    }),
    withoutRequestOnlyWindows: limits => limits?.retained,
  });
  const reasons = [undefined, 'usage-limit', 'overloaded'];
  const failures = ['other', 'usage-limit', 'retry-later'];
  const states = ['ready', 'usage-limit', 'other'];
  const statuses = [undefined, 'allowed', 'allowed_warning', 'rejected'];
  const eventWindow = { id: 'event' };

  function engineFailure(failure, overloaded, windows) {
    return Object.assign(new EngineFailure('classified'), {
      failure, cause: overloaded ? 'overloaded' : undefined, windows,
    });
  }

  function account(args) {
    const [id, removed, found, sameEngine, blocked, state, limited, pinned, engineSlot,
      hasBlockedDetail, hasInfoDetail, useCredits, creditUse, credits, unsupported, reply] = args;
    const accountId = id ? ['account-id', '작업자-42'][engineSlot] : undefined;
    const engine = engines[engineSlot];
    const readinessEngine = sameEngine ? engine : engines[1 - engineSlot];
    const name = ['Worker account', '연결 계정 {detail}'][engineSlot];
    const status = [limited ? 'usage-limit' : 'ready', 'login-required',
      unsupported ? 'unsupported-version' : 'missing', 'checking', 'unknown'][state];
    const blockedI18n = hasBlockedDetail ? lair.wire('wireWork.policy.reason.accountBlocked',
      { name, blocked: '권한 변경', blockedEn: 'permissions changed' }) : undefined;
    const detailI18n = hasInfoDetail ? lair.wire('wireEngine.detail.versionFailed',
      { name: lair.ENGINE_LABELS[readinessEngine], reason: '도구 없음', reasonEn: 'tool absent', path: '/opt/engine' }) : undefined;
    const limits = { windows: limited ? [liveWindow] : [], credits: { hasCredits: Boolean(credits), unlimited: false } };
    const info = { state: status, detailI18n, limits };
    const mainAccount = pinned ? accountId : 'another-account';
    const turn = engineSlot ? 'turn-한글' : 'main-turn';
    const ref = {};
    const calls = [];
    const deps = {
      engineLoginBlocked: () => removed ? { text: 'login removed' } : undefined,
      engineInfo: () => info,
      defaultCreditUse: () => Boolean(creditUse),
      readiness: requested => {
        assert.equal(requested, accountId);
        return found ? { engine: readinessEngine, name, info, blocked: Boolean(blocked), blockedI18n,
          creditUse: Boolean(creditUse) } : undefined;
      },
      turnAccountId: () => mainAccount,
      refOf: (requested, pinnedTurn) => {
        calls.push(requested, pinnedTurn);
        if (reply === 2) throw new Error('credential slot is gone');
        if (reply === 3) throw 'account reference no longer exists';
        return reply === 1 ? undefined : ref;
      },
    };
    const result = lair.resolveWorkerAccount(deps, 'session', turn, engine, accountId, Boolean(useCredits));
    const wire = result.errorI18n;
    const allowed = ['error', 'errorI18n', 'account', 'ref'];
    assert.ok(Object.keys(result).every(key => allowed.includes(key)));
    if (wire) {
      const keys = wire.key === 'wireWork.deleg.accountMissing' ? ['engine', 'name'] : ['name', 'reason', 'reasonEn'];
      assert.deepEqual(Object.keys(wire.args).sort(), keys);
    }
    if (result.ref !== undefined) assert.equal(result.ref, ref);
    if (result.account) assert.deepEqual(Object.keys(result.account).sort(), ['id', 'name']);

    const blockArgs = [Number(lair.limitBlocksNoCredits(engine, info)),
      Number(lair.limitBlocksPicked(engine, info, true))];
    const harness = ['A', ...[accountId, engine, lair.ENGINE_LABELS[engine]].map(encode),
      removed, useCredits, creditUse, ...blockArgs,
      found, encode(readinessEngine), encode(name), blocked,
      ...['ko', 'en'].map(language => encode(lair.wireLocal(blockedI18n, undefined, language))),
      status, ...['ko', 'en'].map(language => encode(lair.wireLocal(detailI18n, undefined, language))),
      creditUse, ...blockArgs, encode(mainAccount), encode(turn), reply].join(' ');
    const outcome = result.error !== undefined ? 'error' : result.account ? 'picked' : 'default';
    const fields = [outcome, result.error, wire?.key, wire?.args.name, wire?.args.engine, wire?.args.reason,
      wire?.args.reasonEn, result.account?.id, result.account?.name, result.ref === ref ? 'handle' : undefined, ...calls];
    return [harness, fields.map(encode).join(',')];
  }

  return { account, actual(kind, args) {
    switch (kind) {
      case 'R': {
        const [engine, error, failure, overloaded, usage, overload] = args;
        textUsage = usage;
        textOverload = overload;
        const errors = [
          [engineFailure(failures[failure], overloaded)],
          ['not an Error', Object.assign(new Error('aborted'), { name: 'AbortError' }),
            new WorkerTimeoutError('timeout')],
          [new Error('text')],
        ][error];
        const codes = errors.map(value => reasons.indexOf(lair.workerLimitReason(engines[engine], value)));
        assert.ok(codes.every(code => code >= 0 && code === codes[0]));
        return codes[0];
      }
      case 'C': {
        const [event, eh, eu, eb, ep, current, ch, cu, cb, cp] = args;
        const creditsOf = (has, unlimited, balance, present) => ({
          hasCredits: Boolean(has), unlimited: Boolean(unlimited), ...(present ? { balance } : {}),
        });
        const before = current ? creditsOf(ch, cu, cb, cp) : undefined;
        const credits = event ? creditsOf(eh, eu, eb, ep) : undefined;
        const info = { state: 'ready', ...(before ? { limits: { credits: before, windows: [] } } : {}) };
        const after = lair.limitEventState(info, { credits }).limits?.credits;
        if (after === before) return 0;
        assert.equal(after, credits);
        assert.ok(credits);
        return 1;
      }
      case 'E': {
        const [state, status, reset, evidence] = args;
        const retained = { windows: [] };
        const info = { state: states[state], limits: { retained, windows: evidence ? [liveWindow] : [] },
          ...(status === 3 ? {} : { limitResetsAt: priorReset }) };
        const result = lair.limitEventState(info, {
          status: statuses[status], resetsAt: reset ? resetTime : undefined,
        });
        if (result === info) return 0;
        if (result.available === true && result.state === 'usage-limit') {
          assert.ok(result.limitResetsAt === undefined || result.limitResetsAt === resetTime);
          return result.limitResetsAt === undefined ? 1 : 2;
        }
        assert.ok(!Object.hasOwn(result, 'limitResetsAt'));
        assert.equal(result.limits, retained);
        assert.equal(result.state, state === 1 ? 'ready' : info.state);
        return state === 1 ? 3 : 4;
      }
      case 'W': {
        const [previous, state, engine, reason, windows] = args;
        const limits = { windows: [{ id: 'previous' }] };
        const info = previous ? { state: states[state], limits, limitResetsAt: priorReset } : undefined;
        const error = engineFailure(failures[reason], reason === 2, windows ? [eventWindow] : undefined);
        const result = lair.workerLimitState(info, engines[engine], error);
        if (result === undefined) return 0;
        assert.equal(result.state, 'usage-limit');
        assert.equal(result.available, true);
        assert.equal(result.limitResetsAt, priorReset);
        if (result.limits === limits) return 1;
        assert.equal(result.limits.merged, true);
        assert.equal(result.limits.full, false);
        assert.deepEqual(Array.from(result.limits.windows), [...limits.windows, eventWindow]);
        return 2;
      }
      default: throw new Error('unknown entry ' + kind);
    }
  } };
}

function judge(copy, casesPath, harnessPath) {
  const { account, actual } = makeOracle(copy);
  const harnessRows = [];
  const { cases } = JSON.parse(readFileSync(casesPath, 'utf8'));
  let failed = false;
  const results = cases.flatMap(line => {
    const [kind, ...words] = line.split(' ');
    if (kind === 'A' || kind === 'B') {
      const args = words.map(Number);
      const variants = kind === 'A'
        ? bits.flatMap(unsupported => bits.map(useCredits => [...args, 0, 1, 1, useCredits, 1, 0, unsupported, 0]))
        : [args];
      return variants.map(variant => {
        const [harness, outcome] = account(variant);
        harnessRows.push(harness);
        return [outcome, outcome, '-'].join('\t');
      });
    }
    harnessRows.push(line);
    assert.equal(words.length, domains[kind].length, line);
    const args = words.map((word, i) => {
      const value = kind === 'C' && (i === 3 || i === 8)
        ? (word === '-' ? '' : word) : Number(word);
      assert.ok(domains[kind][i].includes(value), line);
      return value;
    });
    const ts = actual(kind, args);
    const expected = spec(kind, args);
    if (ts !== expected) {
      failed = true;
      process.stderr.write(line + '\n');
    }
    return [ts, expected, '-'].join('\t');
  });
  if (harnessPath) writeFileSync(harnessPath, harnessRows.join('\n') + '\n');
  process.stdout.write(results.join('\n') + '\n');
  if (failed) process.exitCode = 1;
}

const cli = process.argv.slice(2);
if (cli[0] === '--generate') {
  const [, file, seed, count] = cli;
  assert.ok(cli.length === 4 && Number.isSafeInteger(Number(seed))
    && Number.isSafeInteger(Number(count)) && Number(count) >= 0);
  writeFileSync(file, JSON.stringify({ cases: buildCases(Number(seed), Number(count)) }) + '\n');
} else {
  const copy = cli[0] === '--lair-copy' ? cli.splice(0, 2)[1] : undefined;
  assert.ok(cli.length === 1 || cli.length === 2,
    'usage: node judge.mjs [--lair-copy DIR] cases.json [harness-cases.txt]');
  judge(copy, ...cli);
}
