import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { posix } from 'node:path';
import { DatabaseSync } from 'node:sqlite';

const [source, ...executables] = process.argv.slice(2);
const lines = readFileSync(source, 'utf8').split('\n');
const code = [
  ...lines.slice(40, 47), ...lines.slice(258, 319),
].join('\n').replace('export async function runArchiveJob', 'async function runArchiveJob');
const increment = 'deleted += ids.length;';
const commit = "db.exec('commit');";
const progress = code.split('\n').find(line => line.includes('bytesRead: deleted')).trim();
assert.ok(code.includes(increment) && code.includes(commit));
const port = code.replace(increment, 'deleted = advance(deleted, ids.length);');
const deps = ['openArchiveWrite', 'JobError', 'ZipError', 'archivePaths', 'readdir', 'join', 'unlink', 'advance'];
const compile = text => new Function(...deps, stripTypeScriptTypes(text) + '\nreturn runArchiveJob;');
const original = compile(code);
const candidate = compile(port);
const oracleTotal = new Function('deleted', 'ids', 'return ' + increment);
const sha = '01' + 'a'.repeat(62);
const staleSha = '01' + 'b'.repeat(62);
const dataDir = '/synthetic';
const sourceId = 'target';

class ZipError extends Error {}
class JobError extends Error {
  constructor(code) {
    super(code);
    this.code = code;
  }
}

function fixtureDb(fixture, trace) {
  const sql = new DatabaseSync(':memory:');
  sql.exec(`
    pragma foreign_keys = on;
    create table sources (id text primary key);
    create table conversations (id integer primary key);
    create table source_conversations (
      source_id text references sources on delete cascade,
      conversation_id integer references conversations on delete cascade,
      primary key(source_id, conversation_id)
    );
    create table messages (id integer primary key, conversation_id integer references conversations on delete cascade);
    create table fts (rowid integer primary key);
    create table files (message_id integer references messages on delete cascade, sha text);
    insert into sources values ('target'), ('other');
  `);
  const addConv = sql.prepare('insert into conversations values (?)');
  const addSource = sql.prepare('insert into source_conversations values (?, ?)');
  const addMsg = sql.prepare('insert into messages values (?, ?)');
  const addFts = sql.prepare('insert into fts values (?)');
  const addFile = sql.prepare('insert into files values (?, ?)');
  const exclusive = new Set();
  function insert(id, shared) {
    addConv.run(id);
    addSource.run(sourceId, id);
    if (shared) addSource.run('other', id);
    else exclusive.add(id);
    for (const mid of [id * 2, id * 2 + 1]) {
      addMsg.run(mid, id);
      addFts.run(mid);
    }
    if (shared) addFile.run(id * 2, sha);
  }
  for (let id = 1; id <= fixture.exclusive; id++) insert(id, false);
  for (const id of fixture.shared ?? []) insert(id, true);

  let transaction = 0;
  let deletes = 0;
  let snapshot;
  const db = {
    prepare(query) {
      const statement = sql.prepare(query);
      if (query.startsWith('delete from conversations')) {
        return { run(id) {
          if (transaction === fixture.failDelete && ++deletes === 3) {
            trace.push(['delete-failed', transaction]);
            throw new Error('synthetic deletion failure');
          }
          return statement.run(id);
        } };
      }
      if (query.startsWith('delete from sources')) {
        return { run(id) {
          statement.run(id);
          trace.push(['source-unlink', id]);
        } };
      }
      return statement;
    },
    exec(query) {
      if (query === 'begin immediate') transaction++;
      if (query === 'commit' && transaction === fixture.failCommit) {
        trace.push(['commit-failed', transaction]);
        throw new Error('synthetic commit failure');
      }
      sql.exec(query);
      trace.push([query, transaction]);
      if (query === 'commit' && transaction === 1 && fixture.addAfterFirst) {
        insert(fixture.exclusive + 1, false);
        trace.push(['source-row-added']);
      }
    },
    close() {
      const ids = query => sql.prepare(query).all().map(row => Object.values(row)[0]);
      const remaining = ids('select id from conversations order by id');
      snapshot = {
        exclusiveCount: remaining.filter(id => exclusive.has(id)).length,
        shared: remaining.filter(id => !exclusive.has(id)),
        sources: ids('select id from sources order by id'),
        links: sql.prepare('select * from source_conversations order by source_id, conversation_id').all(),
        messages: ids('select id from messages order by id'),
        fts: ids('select rowid from fts order by rowid'),
      };
      sql.close();
      trace.push(['close']);
    },
  };
  return { db, snapshot: () => snapshot };
}

async function replay(launch, fixture, advance) {
  const trace = [];
  const opened = fixture.absent ? undefined : fixtureDb(fixture, trace);
  const openArchiveWrite = (...args) => {
    assert.deepEqual(args, [dataDir, false]);
    trace.push(['open']);
    return opened ? { db: opened.db } : { state: 'absent' };
  };
  const archivePaths = dir => ({ files: posix.join(dir, 'files') });
  const readdir = async dir => {
    trace.push(['read-dir', dir]);
    return dir.endsWith('/01') ? [sha, staleSha, 'partial.tmp'] : ['01', 'skip'];
  };
  const unlink = async path => { trace.push(['unlink', path]); };
  const run = launch(openArchiveWrite, JobError, ZipError, archivePaths, readdir, posix.join, unlink, advance);
  await run({ op: 'delete', dataDir, sourceId }, event => trace.push(['send', event]));
  return { trace, state: opened?.snapshot() };
}

const fixed = [
  { name: 'absent', absent: true, progress: [] },
  { name: 'empty', exclusive: 0, progress: [0] },
  { name: 'one', exclusive: 1, progress: [0, 1] },
  { name: '199', exclusive: 199, progress: [0, 199] },
  { name: '200', exclusive: 200, progress: [0, 200] },
  { name: '201', exclusive: 201, progress: [0, 200, 201] },
  { name: '401-mixed', exclusive: 401, shared: [800, 801], progress: [0, 200, 400, 401] },
  { name: 'shared-only', exclusive: 0, shared: [800], progress: [0] },
  { name: 'second-delete-failure', exclusive: 401, shared: [800], failDelete: 2, progress: [0, 200] },
  { name: 'second-commit-failure', exclusive: 201, shared: [800], failCommit: 2, progress: [0, 200] },
  { name: 'fixed-initial-count', exclusive: 200, addAfterFirst: true, progress: [0, 200, 201] },
];

function verify(fixture, { trace, state }) {
  const progressEvents = trace.filter(([name, event]) => name === 'send' && event.type === 'progress');
  assert.deepEqual(progressEvents.map(([, event]) => event), fixture.progress.map(deleted => ({
    type: 'progress', phase: 'delete', bytesRead: deleted, conversations: deleted, bytesTotal: fixture.exclusive,
  })), fixture.name);
  const failed = Boolean(fixture.failDelete || fixture.failCommit);
  assert.deepEqual(trace.at(-1), ['send', failed ? { type: 'error', code: 'read-failed' } : { type: 'done' }], fixture.name);
  if (fixture.absent) {
    assert.deepEqual(trace, [['open'], ['send', { type: 'done' }]]);
    return;
  }
  const committed = fixture.progress.length - 1;
  const tx = Array.from({ length: committed }, (_, i) => [
    ['begin immediate', i + 1], ['commit', i + 1], progressEvents[i + 1],
  ]).flat();
  if (failed) tx.push(['begin immediate', 2], [fixture.failDelete ? 'delete-failed' : 'commit-failed', 2], ['rollback', 2]);
  assert.deepEqual(trace.filter(([kind, event]) => ['begin immediate', 'commit', 'commit-failed',
    'delete-failed', 'rollback'].includes(kind) || (kind === 'send' && event.type === 'progress')),
  [progressEvents[0], ...tx], fixture.name);
  assert.deepEqual(trace.at(-2), ['close']);
  const shared = fixture.shared ?? [];
  assert.deepEqual(state.shared, shared);
  assert.equal(state.exclusiveCount, failed ? fixture.exclusive - fixture.progress.at(-1) : 0);
  assert.deepEqual(state.sources, failed ? ['other', 'target'] : ['other']);
  const remaining = failed ? Array.from({ length: state.exclusiveCount }, (_, i) => i + 201) : [];
  const otherLinks = shared.map(conversation_id => ({ source_id: 'other', conversation_id }));
  const targetLinks = [...remaining, ...shared].map(conversation_id => ({ source_id: 'target', conversation_id }));
  assert.deepEqual(state.links.map(row => ({ ...row })), failed ? [...otherLinks, ...targetLinks] : otherLinks);
  assert.deepEqual(state.messages, [...remaining, ...shared].flatMap(id => [id * 2, id * 2 + 1]));
  assert.deepEqual(state.fts, state.messages);
  const sweep = trace.slice(failed ? -2 : trace.findIndex(([kind]) => kind === 'source-unlink'), -2);
  assert.deepEqual(sweep, failed ? [] : [
    ['source-unlink', sourceId], ['read-dir', '/synthetic/files'], ['read-dir', '/synthetic/files/01'],
    ...(shared.length ? [] : [['unlink', '/synthetic/files/01/' + sha]]),
    ['unlink', '/synthetic/files/01/' + staleSha],
  ]);
}

const expected = new Map();
function record(previous, batch) {
  const result = oracleTotal(previous, { length: batch });
  expected.set(`${previous} ${batch}`, String(result));
  return result;
}
const reference = [];
for (const fixture of fixed) {
  const trace = await replay(original, fixture);
  verify(fixture, trace);
  assert.deepEqual(await replay(candidate, fixture, record), trace, fixture.name);
  reference.push(trace);
}

const mutants = [
  ['fixed-200', 'one', code.replace(increment, 'deleted += 200;')],
  ['reset-carry', '401-mixed', code.replace(increment, 'deleted = ids.length;')],
  ['publish-before-commit', 'second-commit-failure',
    code.replace(increment, '').replace(progress, '').replace(commit, `${increment}\n${progress}\n${commit}`)],
];
for (const [name, witness, text] of mutants) {
  const i = fixed.findIndex(fixture => fixture.name === witness);
  assert.notEqual(text, code);
  assert.notDeepEqual(await replay(compile(text), fixed[i]), reference[i], name);
  console.log('killed ' + name + ' with ' + witness);
}

let seed = 0x414b5801;
function next() {
  seed ^= seed << 13;
  seed ^= seed >>> 17;
  seed ^= seed << 5;
  return seed >>> 0;
}
for (let batch = 1; batch <= 200; batch++) record(0, batch);
for (let i = 0; i < 20_000; i++) {
  const previous = (next() % 0x1fffff) * 2 ** 32 + next();
  record(previous, 1 + next() % 200);
}
// Exact JavaScript limits and additional native usize limits.
record(Number.MAX_SAFE_INTEGER - 200, 200);
const max = (1n << 64n) - 1n;
for (const batch of [1, 199, 200]) expected.set(`${max - BigInt(batch)} ${batch}`, String(max));
const keys = [...expected.keys()];
const payload = keys.join('\n') + '\n';
const digest = createHash('sha256').update(payload).update(JSON.stringify(reference)).digest('hex');
console.log(`seed 0x414b5801; ${keys.length} scalar cases; ${fixed.length} fixed deletes; evidence ${digest}`);
for (const executable of executables) {
  const actual = execFileSync(executable, { input: payload, encoding: 'utf8', maxBuffer: 8 << 20 }).trimEnd().split('\n');
  assert.deepEqual(actual, [...expected.values()], executable);
  const outputs = new Map(keys.map((key, i) => [key, Number(actual[i])]));
  for (const [i, fixture] of fixed.entries()) {
    const result = await replay(candidate, fixture, (previous, batch) => outputs.get(`${previous} ${batch}`));
    assert.deepEqual(result, reference[i], fixture.name);
  }
  console.log(executable + ': zero scalar and complete delete-trace differences');
}
