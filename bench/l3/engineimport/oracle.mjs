// oracle.mjs
// Usage: node oracle.mjs <extracted Lair path containing src> <new cases dir>
// Requires Node.js 26. All engine storage is synthetic.

import assert from 'node:assert/strict';
import { EventEmitter } from 'node:events';
import { writeSync } from 'node:fs';
import {
  mkdir, mkdtemp, readFile, readdir, rm, utimes, writeFile,
} from 'node:fs/promises';
import { stripTypeScriptTypes } from 'node:module';
import { tmpdir } from 'node:os';
import { dirname, join, resolve, sep } from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import { pathToFileURL } from 'node:url';

import {
  generateCases, NOW, MTIME, THREAD, FOLDER,
} from './generator.mjs';

const ENGINES = ['claude', 'grok', 'qwen', 'codex', 'opencode'];
const MODULES = ['tail', 'plan', 'bound', ...ENGINES];
const FILE_ENGINES = new Set(['claude', 'grok', 'qwen']);

const EXPORT_NAMES = {
  claude: ['listClaude', 'readClaude'],
  grok: ['listGrok', 'readGrok'],
  qwen: ['listQwen', 'readQwen'],
  codex: ['listCodex', 'readCodex'],
  opencode: ['listOpencode', 'readOpencode'],
};

const parse = buffer => JSON.parse(buffer.toString('utf8'));
const moduleURL = path => pathToFileURL(path).href;

async function fixedFile(path, contents) {
  await mkdir(dirname(path), { recursive: true, mode: 0o700 });
  await writeFile(path, contents, { flag: 'wx', mode: 0o600 });
  const stamp = new Date(MTIME);
  await utimes(path, stamp, stamp);
}

// These imports are outside the engine-import implementation.
// Unexpected use must fail the oracle instead of touching the host.
const bridgeSource = `
export const hooks = Object.create(null);

function unsupported(name) {
  return (...args) => {
    const error = new Error("Unexpected external dependency: " + name);
    hooks.failure = error;
    throw error;
  };
}

export const accountHome = unsupported("accountHome");
export const childEnvironment = unsupported("childEnvironment");
export const findCodex = unsupported("findCodex");
export const prepareCodexAccount = unsupported("prepareCodexAccount");
export const systemTaskkillPath = unsupported("systemTaskkillPath");

export function homedir() {
  if (!hooks.home) throw new Error("Synthetic home is not installed");
  return hooks.home;
}

export function spawnEngine(...args) {
  try {
    if (!hooks.spawnEngine) throw new Error("Unexpected engine start");
    return hooks.spawnEngine(...args);
  } catch (error) {
    hooks.failure = error;
    throw error;
  }
}

export async function withRpcChild(...args) {
  if (!hooks.withRpcChild) {
    const error = new Error("Unexpected RPC child");
    hooks.failure = error;
    throw error;
  }
  return hooks.withRpcChild(...args);
}
`;

// Re-export the actual tail module, replacing only Codex's imported transport.
const codexTailSource = `
export * from "./tail.mjs";
export { withRpcChild } from "./bridge.mjs";
`;

const EXTERNAL_IMPORTS = new Set([
  '../accounts',
  '../codex-engine',
  '../codex-home',
  '../engine-children',
  '../windows-system',
]);

function rewriteImports(code, name) {
  let codexTransport = false;

  const result = code.replace(
    /^(\s*import\s*\{[^}]*\}\s*from\s*)(['"])([^'"]+)\2/gm,
    (original, prefix, quote, specifier) => {
      let target;

      if (specifier === 'node:os') {
        target = './bridge.mjs';
      } else if (specifier.startsWith('node:')) {
        return original;
      } else if (EXTERNAL_IMPORTS.has(specifier)) {
        target = './bridge.mjs';
      } else if (specifier === '../../shared/engine-import') {
        target = './engine-import.mjs';
      } else if ((name === "codex" || name === "grok") && specifier === "./tail") {
        assert.match(prefix, /\bwithRpcChild\b/);
        codexTransport = true;
        target = './codex-tail.mjs';
      } else if (
        specifier.startsWith('./') &&
        MODULES.includes(specifier.slice(2))
      ) {
        target = `${specifier}.mjs`;
      } else {
        throw new Error(`Unexpected import in ${name}: ${specifier}`);
      }

      return `${prefix}${quote}${target}${quote}`;
    },
  );

  if (name === 'codex') {
    assert.ok(codexTransport, 'Codex transport import was not replaced');
  }

  return result;
}

async function loadOracle(lairRoot, moduleDir) {
  const src = join(lairRoot, 'src');
  const backend = join(src, 'backend', 'engine-import');

  await mkdir(moduleDir, { mode: 0o700 });
  await fixedFile(join(moduleDir, 'bridge.mjs'), bridgeSource);
  await fixedFile(join(moduleDir, 'codex-tail.mjs'), codexTailSource);

  for (const name of [...MODULES, 'engine-import']) {
    const sourcePath = name === 'engine-import'
      ? join(src, 'shared', 'engine-import.ts')
      : join(backend, `${name}.ts`);

    const source = await readFile(sourcePath, 'utf8');

    // Node 26 only strips types. Expand the one parameter property.
    const javascript = stripTypeScriptTypes(source.replace(
      'constructor(private readonly isoOf: (value: unknown) => string | undefined) {}',
      'constructor(isoOf) { this.isoOf = isoOf; }',
    ));

    await fixedFile(
      join(moduleDir, `${name}.mjs`),
      rewriteImports(javascript, name),
    );
  }

  const load = name => import(moduleURL(join(moduleDir, `${name}.mjs`)));
  const { hooks } = await load('bridge');
  const tail = await load('tail');
  const bound = await load('bound');
  const engines = {};

  for (const name of ENGINES) {
    const module = await load(name);
    const [listName, readName] = EXPORT_NAMES[name];
    assert.equal(typeof module[listName], 'function');
    assert.equal(typeof module[readName], 'function');
    engines[name] = {
      list: module[listName],
      read: module[readName],
      module,
    };
  }

  assert.equal(typeof bound.boundSessionIndex, 'function');
  assert.equal(typeof bound.boundThreadIndex, 'function');

  return { hooks, tail, bound, engines };
}

function resetHooks(hooks, home) {
  for (const key of Object.keys(hooks)) delete hooks[key];
  hooks.home = home;
}

function checkHooks(hooks) {
  if (hooks.failure) throw hooks.failure;
}

function installCodex(hooks, input, tail) {
  function checkResponse(response) {
    const err = response.rpcError;
    if (err) throw new tail.RpcResponseError(err.message, err.code);
  }
  const fixture = parse(input);
  assert.ok(Array.isArray(fixture.pages));
  assert.ok(fixture.thread && fixture.list);

  const calls = {
    list: 0,
    read: 0,
    pages: 0,
  };

  hooks.withRpcChild = async (options, work) => {
    assert.equal(options.engine, 'codex');
    assert.equal(options.cwd, hooks.home);

    let initialized = false;
    let notified = false;
    let pageIndex = 0;
    let nextCursor;

    const rpc = {
      failure: undefined,

      async request(method, params) {
        try {
          if (method === 'initialize') {
            assert.equal(initialized, false);
            initialized = true;
            return {};
          }

          assert.ok(initialized && notified);

          switch (method) {
            case 'thread/list':
              calls.list++;
              if (process.platform !== 'win32') {
                assert.deepEqual(params.cwd, [FOLDER]);
              }
              checkResponse(fixture.list);
              return fixture.list;

            case 'thread/read':
              calls.read++;
              assert.equal(params.threadId, THREAD);
              assert.equal(params.includeTurns, false);
              checkResponse(fixture.thread);
              return { thread: fixture.thread };

            case 'thread/turns/list': {
              assert.equal(params.threadId, THREAD);
              assert.equal(params.sortDirection, 'desc');
              assert.equal(params.itemsView, 'summary');
              assert.equal(params.cursor, nextCursor);

              const page = fixture.pages[pageIndex++];
              assert.ok(page, `Unprovided Codex page ${pageIndex}`);

              calls.pages++;
              checkResponse(page);
              nextCursor = page.nextCursor;
              return page;
            }

            default:
              throw new Error(`Unexpected Codex RPC method: ${method}`);
          }
        } catch (error) {
          if (error instanceof tail.RpcResponseError) throw error;
          hooks.failure = error;
          throw error;
        }
      },

      notify(method) {
        try {
          assert.equal(method, 'initialized');
          assert.ok(initialized);
          notified = true;
        } catch (error) {
          hooks.failure = error;
          throw error;
        }
      },
    };

    return work(rpc);
  };

  return () => {
    assert.equal(calls.list, 1);
    assert.equal(calls.read, 1);
    assert.ok(calls.pages <= fixture.pages.length);
  };
}

async function installOpencode(hooks, home, input, meta) {
  const row = parse(meta);
  assert.equal(row.id, THREAD);
  assert.ok(Number.isSafeInteger(row.messages) && row.messages >= 0);

  const path = join(home, 'opencode.db');
  const db = new DatabaseSync(path);

  try {
    db.exec(`
      CREATE TABLE session (
        id TEXT PRIMARY KEY,
        directory TEXT,
        title TEXT,
        time_updated INTEGER,
        parent_id TEXT,
        time_archived INTEGER
      );

      CREATE TABLE message (
        id INTEGER PRIMARY KEY,
        session_id TEXT
      );
    `);

    db.prepare(`
      INSERT INTO session
        (id, directory, title, time_updated, parent_id, time_archived)
      VALUES (?, ?, ?, ?, ?, ?)
    `).run(
      row.id,
      row.directory,
      row.title,
      row.time_updated,
      row.parent_id,
      row.time_archived,
    );

    const insert = db.prepare('INSERT INTO message (session_id) VALUES (?)');
    db.exec('BEGIN');
    for (let i = 0; i < row.messages; i++) insert.run(row.id);
    db.exec('COMMIT');
  } finally {
    db.close();
  }

  const stamp = new Date(MTIME);
  await utimes(path, stamp, stamp);

  let exportsStarted = 0;

  hooks.spawnEngine = (engine, binary, args, options) => {
    assert.equal(engine, 'opencode');
    assert.equal(binary, 'synthetic-opencode');
    assert.deepEqual(args, ['--pure', 'export', THREAD]);
    assert.equal(options.cwd, home);
    assert.equal(options.shell, false);

    const fd = options.stdio[1];
    assert.ok(Number.isInteger(fd) && fd >= 0);

    exportsStarted++;
    assert.equal(exportsStarted, 1);

    // runExport owns the descriptor. Write to it without closing it.
    let offset = 0;
    while (offset < input.length) {
      const written = writeSync(fd, input, offset, input.length - offset);
      assert.ok(written > 0);
      offset += written;
    }

    const child = new EventEmitter();
    child.exitCode = null;
    child.signalCode = null;
    child.kill = signal => {
      child.signalCode = signal;
      return true;
    };

    // waitExport installs its listeners immediately after spawnEngine returns.
    queueMicrotask(() => {
      child.exitCode = 0;
      child.emit('close', 0, null);
    });

    return child;
  };

  return read => {
    if (read.error === 'not-found') {
      assert.equal(exportsStarted, 0);
    } else {
      assert.equal(exportsStarted, 1);
    }
  };
}

async function installFileEngine(oracle, fixture, home) {
  const { engine, input, meta } = fixture;
  const module = oracle.engines[engine].module;

  if (fixture.active) {
    const path = engine === 'claude' ? join(home,'sessions','live.json') : join(home,'active_sessions.json');
    await fixedFile(path, JSON.stringify(fixture.active));
  }
  switch (engine) {
    case 'claude': {
      const project = module.claudeProjectName(FOLDER, {});
      const path = join(home, 'projects', project, `${THREAD}.jsonl`);
      await fixedFile(path, input);
      break;
    }

    case 'qwen': {
      const project = module.qwenProjectName(FOLDER, process.platform);
      const path = join(home, 'projects', project, 'chats', `${THREAD}.jsonl`);
      await fixedFile(path, input);
      break;
    }

    case 'grok': {
      const dir = join(home, 'sessions', encodeURIComponent(FOLDER), THREAD);
      await fixedFile(join(dir, 'summary.json'), meta);
      await fixedFile(join(dir, 'chat_history.jsonl'), input);
      break;
    }

    default:
      throw new Error(`Unknown file engine: ${engine}`);
  }
}

function normalizeList(engine, home, items) {
  assert.ok(Array.isArray(items));

  if (!FILE_ENGINES.has(engine)) return items;

  return items.map(item => {
    if (item.path === undefined) return item;

    assert.ok(
      item.path.startsWith(home + sep),
      `Unexpected synthetic path: ${item.path}`,
    );

    const suffix = item.path.slice(home.length).split(sep).join('/');
    return { ...item, path: `/home${suffix}` };
  });
}

function boundExpected(oracle, input) {
  const sessions = parse(input);
  assert.ok(Array.isArray(sessions));

  const isTemporary = id => id.startsWith('temp-');
  const index = oracle.bound.boundSessionIndex(sessions, isTemporary);
  const threads = oracle.bound.boundThreadIndex(sessions, isTemporary);

  assert.deepEqual([...index.keys()], [...threads]);
  return [...index.entries()];
}

async function engineExpected(oracle, fixture, home) {
  const { engine, input, meta } = fixture;
  const { hooks, tail, engines } = oracle;
  const implementation = engines[engine];

  assert.ok(implementation, `Unknown engine: ${engine}`);
  resetHooks(hooks, home);

  const source = {
    source: `synthetic-${engine}`,
    engine,
    home,
    kind: 'home',
  };

  const options = {
    signal: new AbortController().signal,
    env: {},
  };

  let verify = () => {};

  if (FILE_ENGINES.has(engine)) {
    await installFileEngine(oracle, fixture, home);
  } else if (engine === 'codex') {
    verify = installCodex(hooks, input, tail);
    options.codex = {
      binary: 'synthetic-codex',
      env: {},
      args: [],
    };
  } else if (engine === 'opencode') {
    verify = await installOpencode(hooks, home, input, meta);
    options.opencode = {
      binary: 'synthetic-opencode',
      tempRoot: home,
    };
  }

  let listError;
  let listed = [];
  try {
    listed = await implementation.list(source, FOLDER, options);
  } catch (error) {
    if (!(error instanceof tail.EngineImportError)) throw error;
    listError = error.code;
  }
  checkHooks(hooks);

  const list = normalizeList(engine, home, listed);

  let read;
  try {
    read = await implementation.read(source, FOLDER, THREAD, options);
  } catch (error) {
    checkHooks(hooks);
    if (!(error instanceof tail.EngineImportError)) throw error;
    read = { error: error.code };
  }

  checkHooks(hooks);
  verify(read);

  for (const item of list) {
    assert.equal(item.thread, THREAD);
  }

  return { list, read, ...(listError ? { listError } : {}) };
}

async function writeCase(outputRoot, fixture, expected) {
  const dir = join(outputRoot, fixture.name);
  await mkdir(dir, { mode: 0o700 });

  await fixedFile(join(dir, 'input'), fixture.input);
  await fixedFile(join(dir, 'meta'), fixture.meta);
  await fixedFile(join(dir, 'active'), fixture.active ? JSON.stringify(fixture.active) : '');
  await fixedFile(join(dir, 'expected'), JSON.stringify(expected));
}

async function main() {
  const args = process.argv.slice(2);
  if (args.length !== 2) {
    throw new Error(
      'Usage: node oracle.mjs <extracted Lair path containing src> <new cases dir>',
    );
  }

  const lairRoot = resolve(args[0]);
  const outputRoot = resolve(args[1]);
  const scratch = await mkdtemp(join(tmpdir(), 'lair-engine-oracle-'));
  const originalNow = Date.now;
  const originalKill = process.kill;
  process.kill = (pid, signal) => {
    assert.equal(signal, 0);
    assert.equal(pid, 73);
    return true;
  };

  try {
    Date.now = () => NOW;

    const oracle = await loadOracle(lairRoot, join(scratch, 'modules'));

    // Refuse to overwrite an existing cases directory.
    await mkdir(outputRoot, { mode: 0o700 });

    const seen = new Set();
    const counts = new Map();

    for (const fixture of generateCases()) {
      const { name, engine, input, meta } = fixture;

      assert.match(name, /^(claude|grok|qwen|codex|opencode|bound|policy|directory)-[a-z0-9-]+$/);
      assert.ok(name.startsWith(`${engine}-`));
      assert.ok(!seen.has(name), `Duplicate case: ${name}`);
      assert.ok(Buffer.isBuffer(input));
      assert.ok(Buffer.isBuffer(meta));

      if (engine !== 'grok' && engine !== 'opencode') {
        assert.equal(meta.length, 0);
      }

      seen.add(name);

      try {
        let expected;

        if (engine === 'bound') {
          expected = boundExpected(oracle, input);
        } else {
          const home = await mkdtemp(join(scratch, 'home-'));

          try {
            expected = engine === "directory" ? await directoryExpected(oracle, input, home)
              : engine === "policy" ? await policyExpected(oracle, input, home) : await engineExpected(oracle, fixture, home);
          } finally {
            resetHooks(oracle.hooks, undefined);
            await rm(home, { recursive: true, force: true });
          }
        }

        await writeCase(outputRoot, fixture, expected);
        counts.set(engine, (counts.get(engine) ?? 0) + 1);
      } catch (error) {
        throw new Error(`Failed to generate ${name}`, { cause: error });
      }
    }

    console.log(`Generated ${seen.size} cases in ${outputRoot}`);
    for (const [engine, count] of counts) {
      console.log(`${engine}: ${count}`);
    }
  } finally {
    process.kill = originalKill;
    Date.now = originalNow;
    await rm(scratch, { recursive: true, force: true });
  }
}

main().catch(error => {
  console.error(error);
  process.exitCode = 1;
});

async function policyExpected(oracle, input, home) {
  const { names, directory, exists, folder, env, thread, canLoad, rejectLoad, sourceRoot, targetRoot } = parse(input);
  const { claude, grok, qwen, opencode } = oracle.engines;
  const { hooks, tail } = oracle;
  resetHooks(hooks, home);
  const origin = join(home, sourceRoot);
  const source = { home: origin, engine: 'grok', kind: 'home', source: 'synthetic' };
  const target = join(home, targetRoot);
  const at = base => join(base, 'sessions', encodeURIComponent(folder), thread);
  const signal = new AbortController().signal;
  const out = {
    claude: claude.module.claudeProjectName(folder, env),
    qwen: qwen.module.qwenProjectName(folder, process.platform),
    global: qwen.module.qwenGlobalDir(env, '/home'),
    runtime: qwen.module.qwenRuntimeDir(env, '/home'),
    data: opencode.module.opencodeDataDir(env).replace(home, '/home'),
    folder: opencode.module.folderKey(folder),
    files: [], skipped: 0, error: '', removed: false,
  };
  await mkdir(at(origin), { recursive: true });
  if (exists) await mkdir(at(target), { recursive: true });
  for (const name of names) {
    if (directory === name) await mkdir(join(at(origin), name));
    else await fixedFile(join(at(origin), name), name);
  }
  hooks.withRpcChild = async (options, work) => {
    assert.equal(options.engine, 'grok');
    assert.equal(options.env.GROK_HOME, target);
    return work({ async request(method, params) {
      if (method === 'initialize') return { agentCapabilities: { loadSession: canLoad } };
      assert.equal(method, 'session/load');
      assert.equal(params.sessionId, thread);
      assert.equal(params.cwd, folder);
      if (rejectLoad) throw new Error('Synthetic session/load failure');
      return {};
    } });
  };
  try {
    const result = await grok.module.copyGrokSession(source, folder, thread, target,
      root => grok.module.grokLoadCheck({ binary: 'synthetic', env: {} }, root, folder, thread, signal), signal);
    assert.equal(result.path, at(target));
    out.files = (await readdir(result.path)).sort();
    for (const name of out.files) assert.equal(await readFile(join(result.path,name),'utf8'),name);
    out.skipped = result.skipped;
    out.removed = await grok.module.removeGrokCopy(target, origin, folder, thread);
    if (!out.removed) assert.deepEqual((await readdir(at(target))).sort(), out.files);
  } catch (error) {
    if (!(error instanceof tail.EngineImportError)) throw error;
    out.error = error.code;
  }
  if (!exists && (out.error || out.removed)) await assert.rejects(readdir(at(target)), {code: 'ENOENT'});
  return out;
}

async function directoryExpected(oracle, input, home) {
  const { engine, base, entries } = parse(input);
  resetHooks(oracle.hooks, home);
  const source = { source: 'synthetic', kind: 'home', engine, home };
  for (const {name, mtime, content} of entries) {
    const file = join(home, base.slice('/home/'.length), name, ...(engine === 'grok' ? ['summary.json'] : []));
    await fixedFile(file, content);
    const stamp = new Date(mtime);
    await utimes(file, stamp, stamp);
  }
  const options = { signal: new AbortController().signal, env: {} };
  const list = await oracle.engines[engine].list(source, FOLDER, options);
  checkHooks(oracle.hooks);
  assert.equal(list.length, engine === 'claude' ? 46 : 50);
  return { list: normalizeList(engine, home, list) };
}
