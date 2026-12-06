import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { stripTypeScriptTypes } from 'node:module';
import vm from 'node:vm';

const [copy, casesFile] = process.argv.slice(2);
const excerpt = fs.readFileSync(new URL('./lair-lines.ts', import.meta.url), 'utf8').replaceAll('\r\n', '\n');
const pinned = fs.readFileSync(path.join(copy, 'src/backend/migrate/work-undo.ts'), 'utf8').replaceAll('\r\n', '\n').split('\n');
// Every section of lair-lines.ts must be the pinned file's lines, byte for byte.
const parts = excerpt.split(/^\/\/ @source (\S+) (\d+)-(\d+)\n/m);
assert.equal(parts[0], '');
assert.ok(parts.length > 1 && (parts.length - 1) % 4 === 0);
for (let i = 1; i < parts.length; i += 4) {
    assert.equal(parts[i], 'src/backend/migrate/work-undo.ts');
    assert.equal(parts[i + 3], pinned.slice(Number(parts[i + 1]) - 1, Number(parts[i + 2])).join('\n') + '\n', `lines ${parts[i + 1]}-${parts[i + 2]}`);
}

// Pieces the excerpt calls but does not hold. Each is a plain read of data the fake builds.
const hidden = new WeakMap();
const sandbox = vm.createContext({
    samePath: (a, b) => a === b,
    relocateScope: (relocate) => relocate,
    projectRulesState: project => hidden.get(project),
    mcpBaseline: () => ({ k: 1 }),
    mcpSecretKeysOf: () => ['s1'],
    mcpOAuthSecretKey: (id, part) => `oauth:${id}:${part}`,
});
vm.runInContext(stripTypeScriptTypes(excerpt.replace(/^\/\/ @source .*\n/gm, '').replaceAll('export function', 'function')), sandbox);
const pieces = vm.runInContext('({ orderOf, emptyValue, foreignField, isOpen, isTarget, judgeThread, judgeMcp, judgeMemory, judgeProject, THREAD_ALLOWED })', sandbox);

const CODES = {
    gone: 1, running: 2, 'thread-requests': 3, 'thread-draft': 4, 'thread-attachments': 5, 'thread-changed': 6, 'thread-linked': 7,
    'project-existed': 8, 'project-chats': 9, 'project-sources': 10, 'project-folders': 11, 'project-rules': 12,
    'project-changed': 13, 'project-linked': 14, 'mcp-applied': 15, 'mcp-called': 16, 'mcp-changed': 17, 'memory-changed': 20, unknown: 21,
};
const code = result => result === undefined ? 0 : CODES[result] ?? assert.fail('Unknown code ' + result);
const iso = ms => new Date(ms).toISOString();
const set = (on, id) => new Set(on ? [id] : ['other']);
const csv = list => list.length ? list.join(',') : '-';
const EMPTIES = [undefined, null, false, ''];
const FULL = ['x', 1, true, [1], { a: 1 }];

function threadRun(row, n, extra = {}) {
    const [found, blocked, bad, draft, attach, changed, bobj, bsame, src, folder, origin, othread, imported, started, same,
        count, present, sthread, last, lref, lstore] = row;
    const turns = [{ id: 't1', imported: true, status: 'completed' }];
    if (bad) turns.push(n % 2 ? { id: 't2', imported: false, status: 'completed' } : { id: 't2', imported: true, status: 'running' });
    const engineThreads = {};
    for (let i = 0; i < count; i++) {
        engineThreads['e' + i] = i === 0 ? (present ? { threadId: sthread, lastTurnId: last ? 't1' : 'tX' } : undefined) : { threadId: 'o', lastTurnId: 't1' };
    }
    const session = { id: 's1', title: 'T', projectPath: same ? '/f' : '/g', model: 'm', turns, engineThreads,
        externalThread: origin ? { thread: othread, importedAt: iso(imported) } : undefined, ...extra };
    if (attach) session[n % 2 ? 'pendingAttachments' : 'excludedScenes'] = [1];
    if (changed) session.zzz = 'x';
    const baseline = bobj ? { model: bsame ? 'm' : 'zz' } : [undefined, null, [], 'x'][n % 4];
    const item = { targetRef: found || n % 2 ? 's1' : '', sourceRef: src, detail: { folder: folder ? '/f' : n % 2 ? '' : 5 }, undo: { baseline } };
    const link = n % 3;
    const ctx = {
        startedAt: iso(started),
        shared: set(lref && link === 0, 's1'), sessionRefs: set(lref && link === 1, 's1'), scheduleRefs: set(lref && link === 2, 's1'),
        deps: {
            session: id => id === 's1' && found ? session : undefined,
            deleteBlocked: () => Boolean(blocked),
            store: {
                readDraft: () => ({ text: draft ? '  x ' : n % 2 ? '   ' : '' }),
                listMessageCommentThreads: () => lstore && link === 0 ? [1] : [],
                commonMemory: { listSession: () => lstore && link === 1 ? [1] : [] },
                readIssueLink: () => lstore && link === 2 ? { x: 1 } : undefined,
            },
        },
    };
    return code(pieces.judgeThread(item, ctx));
}

const PASS = [1, 0, 0, 0, 0, 0, 1, 1, 'p\nth', 1, 1, 'th', 2000, 1000, 1, 1, 1, 'th', 1, 0, 0];
const ALLOWED_NAMES = ['engine', 'createdAt', 'updatedAt', 'seenAt', 'instructionLanguage'];

function threadFields(allowed, empty, attach, n) {
    const extra = {};
    let used = 0;
    let slot = 0;
    allowed.forEach((on, i) => {
        const value = empty[i] ? EMPTIES[(n + i) % 4] : FULL[(n + i) % 5];
        if (on) extra[ALLOWED_NAMES[used++]] = value;
        else if (attach[i]) extra[['pendingAttachments', 'excludedScenes'][slot++]] = value;
        else extra['k' + i] = value;
    });
    assert.ok(used <= ALLOWED_NAMES.length && slot <= 2);
    const result = threadRun(PASS, n, extra);
    return result === 5 ? 2 : result === 6 ? 1 : result === 0 ? 0 : assert.fail('Unexpected ' + result);
}

function mcpRun(row, n) {
    const [found, applied, called, bobj, bsame, tools, secret] = row;
    const server = { id: 'm1', engines: applied && n % 2 ? { a: false, b: true } : { a: false },
        engineApplied: applied && n % 2 === 0 ? true : undefined, tools: tools ? { t: 1 } : {} };
    const secrets = new Set();
    let secretKeys;
    if (secret) {
        secretKeys = n % 2 ? [] : ['s1', 5];
        secrets.add(['s1', 'oauth:m1:client-secret', 'oauth:m1:client', 'oauth:m1:token'][n % 4]);
        if (n % 4 === 0) secretKeys = [5];
    } else {
        secretKeys = n % 2 ? ['s1', 'oauth:m1:client', 'oauth:m1:client-secret'] : undefined;
        if (n % 2) { secrets.add('s1'); secrets.add('oauth:m1:client'); }
    }
    const baseline = bobj ? { k: bsame ? 1 : 2 } : [undefined, null, [], 'x'][n % 4];
    const item = { targetRef: found || n % 2 ? 'm1' : '', undo: { baseline, secretKeys } };
    const ctx = {
        deps: {
            mcp: { mcpServerList: () => found ? [server] : [], mcpHasSecret: key => secrets.has(key) },
            store: { mcpCallExists: () => Boolean(called) },
        },
    };
    return code(pieces.judgeMcp(item, ctx));
}

function memoryRun([found, revnum, reveq], n) {
    const item = { targetRef: found || n % 2 ? 'x1' : '', undo: { rev: revnum ? 5 : n % 2 ? '5' : undefined } };
    const ctx = { deps: { store: { commonMemory: { get: () => found ? { rev: reveq ? 5 : 6 } : undefined } } } };
    return code(pieces.judgeMemory(item, ctx));
}

function projectRun(row, n) {
    const [found, created, started, chats, sources, folders, rules, foreign, nameDiff, pathDiff, worktrees, schedules,
        browserKeys, checkpoints, githubPrs, ruleTargets, delegations, memory, comments, mcpScope, skillScope, people, busy] = row;
    const project = { id: 'p1', name: 'N', path: '/p', createdAt: iso(created) };
    if (folders) project.folders = [{ id: 'f' }]; else if (n % 2) project.folders = [];
    if (foreign >= 0) project['zz' + foreign] = FULL[n % 5];
    else if (n % 3 === 0) project.zzempty = EMPTIES[n % 4];
    hidden.set(project, ['none', 'rules', 'unknown'][rules]);
    const scope = {
        sessionIds: chats ? ['c1', 'c2'] : n % 2 ? [] : ['c1'],
        counts: { worktrees, schedules, browserKeys, checkpoints, githubPrs, ruleTargets, delegations },
    };
    const registered = pathDiff ? '/q' : [undefined, '/p', 5][n % 3];
    const item = { targetRef: found || n % 2 ? 'p1' : '', undo: { path: registered } };
    const ctx = {
        startedAt: iso(started),
        memoryProjects: set(memory, 'p1'),
        deps: {
            project: () => found ? project : undefined,
            relocate: scope,
            projectName: () => nameDiff ? 'other' : 'N',
            store: { readProjectSources: () => sources ? [1] : [], hasDocumentComments: () => Boolean(comments) },
            settings: () => ({
                mcpServers: mcpScope ? [{ scope: { kind: 'project', projectId: 'p1' } }] : [{ scope: { kind: 'project', projectId: 'z' } }, { scope: { kind: 'global' } }],
                lairCustomSkills: skillScope ? [{ projectId: 'p1' }] : n % 2 ? [{ projectId: 'z' }] : undefined,
            }),
            participantHomePeople: () => Array(people).fill(0),
            coeditBusyWithin: () => Boolean(busy),
        },
    };
    return code(pieces.judgeProject(item, ctx, new Set(['c1'])));
}

function emptyValue(kind, count, n) {
    const value = kind === 0 ? EMPTIES[n % 4]
        : kind === 1 ? Array(count).fill(0)
        : kind === 2 ? Object.fromEntries(Array.from({ length: count }, (_, i) => ['k' + i, 1]))
        : [true, 'x', 0, 5, -1, NaN][n % 6];
    return Number(pieces.emptyValue(value));
}

function foreignField(allowed, empty, n) {
    const value = {};
    allowed.forEach((_, i) => { value['k' + i] = empty[i] ? EMPTIES[(n + i) % 4] : FULL[(n + i) % 5]; });
    const names = new Set(allowed.flatMap((on, i) => on ? ['k' + i] : []));
    const key = pieces.foreignField(value, names);
    return key === undefined ? -1 : Number(key.slice(1));
}

const handlers = {
    undo_order: (kinds, seqs) => csv(pieces.orderOf(kinds.map((kind, idx) => ({
        kind: ['memory', 'mcp', 'thread', 'project'][kind] ?? (kind === 4 ? 'rule' : 'common'), seq: seqs[idx], idx,
    }))).map(item => item.idx)),
    is_open: (created, undone) => Number(pieces.isOpen({ undo: { created: Boolean(created), undoneAt: undone ? 'iso' : undefined } })),
    is_target: (created, undone, gone) => Number(pieces.isTarget({ undo: { created: Boolean(created), undoneAt: undone ? 'iso' : undefined, skipped: gone ? 'gone' : undefined } })),
    empty_value: emptyValue,
    foreign_field: foreignField,
    thread_fields: threadFields,
    judge_thread: (...row) => threadRun(row.slice(0, 21), row[21]),
    judge_mcp: (...row) => mcpRun(row.slice(0, 7), row[7]),
    judge_memory: (...row) => memoryRun(row.slice(0, 3), row[3]),
    judge_project: (...row) => projectRun(row.slice(0, 23), row[23]),
};
// Variant selector n is the case index, so each case is reproducible and variants rotate across cases.
const reached = new Map();
const cases = JSON.parse(fs.readFileSync(casesFile, 'utf8'));
cases.forEach(([entry, ...args], n) => {
    const result = handlers[entry](...args, n);
    if (!reached.has(entry)) reached.set(entry, new Set());
    reached.get(entry).add(result);
    console.log(result);
});
for (const [entry, codes] of reached) {
    console.error(entry + ' codes ' + (codes.size > 12 ? codes.size + ' distinct' : [...codes].sort().join(',')));
}
