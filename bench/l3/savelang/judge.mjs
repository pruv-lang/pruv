import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

const [lair, casesPath] = process.argv.slice(2);
const { cases } = JSON.parse(readFileSync(casesPath, 'utf8'));
const now = Date.now;
Date.now = () => 1800000000000;
const load = name => import(pathToFileURL(join(lair, 'src/backend', name + '.ts')).href);
const { conversationLanguages } = await load('conversation-language');
const { postponeRecovery } = await load('recovery-postpone');
const { checkSaveRoot, realSaveRoot } = await load('save-locations');
const { WireError } = await import(pathToFileURL(join(lair, 'src/shared/i18n/wire.ts')).href);

const markers = [undefined, 'screen', 'screen\n', ' screen ', 'other', 'Screen'];
function language(kind, args) {
  const dir = mkdtempSync(join(lair, 'marker-'));
  const markerPath = join(dir, 'instruction-language');
  const marker = index => {
    const value = markers[index];
    if (value === undefined) rmSync(markerPath, { force: true });
    else writeFileSync(markerPath, value);
  };
  let calls = 0;
  const answer = (lang, present) => present ? { lang, changedFrom: 'old' } : undefined;
  const languages = conversationLanguages({
    screen: () => 'screen-lang',
    directory: () => dir,
    answerFor: (session, task) => {
      assert.equal(task, 'task');
      assert.equal(session.instructionLanguage, 'session-lang');
      calls++;
      return answer('host', args[5]);
    },
  });
  const session = { instructionLanguage: 'session-lang', turns: [], delegations: [] };
  try {
    if (kind === 'T') return languages.textLanguageOf(args[0] ? session : undefined);
    if (kind === 'E') {
      const [hasSession, initial, next] = args;
      marker(initial);
      const value = languages.engineLanguageOf(hasSession ? session : undefined);
      if (next < 0) return value;
      marker(next);
      return [value, languages.engineLanguageOf(hasSession ? session : undefined)].join('|');
    }
    const [current, earlier, retry, firstTurn, retryTurn, , initial] = args;
    marker(initial);
    session.delegations.push({ id: 'first', turnId: 'first', retryOf: [undefined, '', 'unknown', 'retry'][retry] });
    session.delegations.push({ id: 'retry', turnId: 'retry' });
    for (const [id, turn] of [['first', firstTurn], ['retry', retryTurn]]) {
      if (turn) session.turns.push({ id, answerLanguage: answer(id, turn === 2) });
    }
    const line = languages.workerAnswerLine(current ? { answerLanguage: answer('current', current === 2) } : undefined,
      session, 'task', [undefined, '', 'unknown', 'first'][earlier]);
    return [line ?? 'none', calls].join('|');
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

function recovery([recoveryId, pendingId, saveOk, delay], postpone = postponeRecovery) {
  const session = recoveryId === null ? {} : { recovery: { id: recoveryId, dueAt: 'old' } };
  const arms = [];
  let saved, changed = 0;
  globalThis.savelangLog = [];
  const result = postpone({
    save: next => {
      assert.notEqual(next, session);
      assert.notEqual(next.recovery, session.recovery);
      assert.equal(next.recovery.id, pendingId);
      assert.equal(next.recovery.dueAt, new Date(1800000000000 + delay).toISOString());
      if (!saveOk) throw new Error('save');
      saved = next;
    },
    changed: () => changed++,
    arm: value => arms.push(value),
  }, session, pendingId, delay);
  assert.equal(result, undefined);
  assert.deepEqual(arms, [delay]);
  return ['saved:' + Number(Boolean(saved)), saved?.recovery.dueAt ?? '-',
    session.recovery?.dueAt ?? '-', 'changed:' + changed,
    'arm:' + delay + 'x' + arms.length, 'log:' + globalThis.savelangLog.length].join('|');
}

async function freshRecovery(args, index) {
  const url = pathToFileURL(join(lair, 'src/backend/recovery-postpone.ts')).href;
  const fresh = await import(url + '?load=' + index);
  assert.notEqual(fresh.postponeRecovery, postponeRecovery);
  return recovery(args, fresh.postponeRecovery);
}

async function location(kind, args) {
  const [canonical, exists] = kind === 'C' ? args : [];
  const [realStatus, statStatus, isDir, same] = kind === 'R' ? args : [];
  const path = '/requested', real = '/canonical';
  const preserved = new WireError({ key: 'wireWork.saveRoot.linked' }, 'upstream');
  const fail = status => {
    if (status === 1) throw new Error('io');
    if (status === 2) throw preserved;
  };
  globalThis.savelangFs = {
    checkFolderRoot: (p, dir) => {
      assert.equal(p, path);
      assert.equal(dir, '/data');
      return { path: canonical, exists };
    },
    realpath: async p => { assert.equal(p, path); fail(realStatus); return real; },
    stat: async p => { assert.equal(p, real); fail(statStatus); return { isDirectory: () => isDir }; },
    samePath: (a, b) => { assert.deepEqual([a, b], [real, path]); return same; },
  };
  let value;
  try {
    value = kind === 'C' ? checkSaveRoot(path, '/data') : await realSaveRoot(path);
  } catch (error) {
    if (!(error instanceof WireError)) throw error;
    if (kind === 'R' && (realStatus === 2 || (realStatus === 0 && statStatus === 2))) {
      assert.equal(error, preserved);
    }
    const code = error.key.split('.').at(-1);
    assert.ok((kind === 'C' ? ['control', 'missing'] : ['linked', 'missing']).includes(code));
    return code;
  }
  assert.equal(value, kind === 'C' ? canonical : real);
  return 'ok';
}

try {
  const lines = [];
  for (const [kind, args] of cases) {
    switch (kind) {
      case 'T': case 'E': case 'A': lines.push(language(kind, args)); break;
      case 'P': lines.push(recovery(args)); break;
      case 'L': lines.push(await freshRecovery(args, lines.length)); break;
      case 'C': case 'R': lines.push(await location(kind, args)); break;
      default: throw new Error('bad case ' + kind);
    }
  }
  if (lines.length) process.stdout.write(lines.join('\n') + '\n');
} finally {
  Date.now = now;
}
