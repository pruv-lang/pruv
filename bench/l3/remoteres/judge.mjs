import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const { forRemote, phoneEngines, ENGINE_IDS: engineIds } = await import(pathToFileURL(join(lair, 'lair.ts')).href);
// run.py derives the selection keys from the cut Lair line and passes them with the cases.
const { selectionKeys, cases } = JSON.parse(readFileSync(casesPath, 'utf8'));

const hex = s => s === '' ? '~' : Buffer.from(s, 'utf8').toString('hex');
const list = xs => xs.length ? xs.map(hex).join(',') : '-';
const flags = xs => xs.length ? xs.map(Number).join(',') : '-';
const commands = info => Boolean(info?.sandbox && 'commands' in info.sandbox);
const kind = info => !info?.sandbox ? 'Absent' : 'commands' in info.sandbox ? 'Commands' : 'Plain';
const sandbox = mode => mode === 0 ? {} : { sandbox: mode === 1 ? { mode } : { mode, commands: null } };

function evaluate(c) {
  const rows = c.resource.map((sessionId, i) => sessionId === null ? null : { id: String(i), sessionId });
  const attention = c.attention.map((sessionId, i) => ({ id: String(i), sessionId }));
  const firstRequest = c.first === null ? null : { sessionId: c.first };
  const folderStatus = Object.fromEntries(c.status.map(path => [path, { ready: true }]));
  const state = {
    rows, attention, folderStatus, firstRun: { firstRequest },
    ...(c.rows === null ? {} : { sessions: c.rows }),
    ...(c.workspace === null ? {} : { workspace: { path: c.workspace } }),
    projects: c.projects.map(path => ({ path })),
    folders: c.folders.map(path => ({ path })),
    session: { temporary: c.selected },
    draft: {},
    ...Object.fromEntries(selectionKeys.map(key => [key, true])),
    engine: sandbox(c.sandbox[0]),
    engines: { codex: sandbox(c.sandbox[1]) },
  };
  const temporaryIds = new Set(c.all.filter(row => row.temporary).map(row => row.id));
  const deps = { isTemporary: id => temporaryIds.has(id), sessions: () => c.all };
  const engines = Object.fromEntries(engineIds.map((id, i) => [id, c.install[i] ? { install: {} } : {}]));
  const enabled = Object.fromEntries(engineIds.map((id, i) => [id, c.enabled[i]]));
  const remote = forRemote(state, deps);

  // Columns sent to Rust are extracted from the input, independent of the oracle result.
  const sessions = state.sessions ?? [];
  const wire = [
    Number(Array.isArray(state.sessions)), Number(Boolean(state.session?.temporary)),
    Number(firstRequest !== null), Number(firstRequest !== null && deps.isTemporary(firstRequest.sessionId)),
    flags(sessions.map(row => Boolean(row.temporary))), list(sessions.map(row => row.id)),
    list(sessions.map(row => row.projectPath)), list(attention.map(item => item.sessionId)),
    list(Object.keys(folderStatus)),
    list([state.workspace?.path ?? '', ...c.projects, ...c.folders.filter(Boolean)]),
    list(c.all.filter(row => row.temporary).map(row => row.projectPath)),
    list(rows.map(row => row?.id ?? 'null')),
    flags(rows.map(row => typeof row?.sessionId === 'string' && deps.isTemporary(row.sessionId))),
    flags(c.enabled), flags(c.install), [kind(state.engine), kind(state.engines.codex)].join(','),
    list(engineIds),
  ].join(' ');

  const expected = [
    remote.sessions === undefined ? 'N' : list(remote.sessions.map(row => row.id)),
    list(remote.attention.map(item => item.id)), list(Object.keys(remote.folderStatus)),
    list(remote.rows.map(row => row?.id ?? 'null')), Number(remote.firstRun.firstRequest === null),
    Number(remote.session === null), Number(remote.draft === null),
    flags(selectionKeys.map(key => Object.hasOwn(remote, key))),
    list(Object.keys(phoneEngines(engines, enabled))),
    flags([commands(remote.engine), commands(remote.engines.codex)]),
    // a stripped engine is a new object; an untouched one is the same object
    flags([remote.engine !== state.engine, remote.engines.codex !== state.engines.codex]),
  ].join('|');
  return [wire, expected].join('\t');
}

for (const c of cases) console.log(evaluate(c));
