import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { runInNewContext } from 'node:vm';

const [sourcePath, casesPath] = process.argv.slice(2);
const lines = readFileSync(sourcePath, 'utf8').split('\n');
const pin = readFileSync(new URL('./lair-lines.sha256', import.meta.url), 'utf8').trim().split('\n');
const excerpt = (first, last) => lines.slice(first - 1, last).join('\n');
assert.equal(pin.length, 156);
for (const [offset, hash] of pin.entries()) {
  const number = offset + 40;
  assert.equal(createHash('sha256').update(lines[number - 1]).digest('hex'), hash,
    'Pinned worktree-ui.ts line ' + number);
}

const app = {};
const folderMemo = new Map();
const chatFolderHereChosen = new Set();
let supports;
let saved;
let folderLookups;
let baseLookups;
const path = '/fixture';
const env = {
  app, folderMemo, chatFolderHereChosen,
  hostSupports: () => supports,
  GUEST_FEATURE_CHAT_FOLDER: 'chat-folder',
  lookupFolder: () => { folderLookups++; },
  readChoices: () => ({[path]: saved}),
  choiceKey: value => value,
  readBaseList: async () => { baseLookups++; return []; },
  Date: {now: () => 0},
};

const api = runInNewContext(stripTypeScriptTypes([
  excerpt(46, 50), excerpt(61, 65), excerpt(70, 71), excerpt(81, 90),
  excerpt(93, 99), excerpt(102, 102), excerpt(105, 105), excerpt(108, 108),
  excerpt(111, 115), excerpt(118, 123), excerpt(132, 134), excerpt(153, 170),
  excerpt(185, 191),
].join('\n')).replace(/^export /gm, '') + '\n' +
  '({chatFolderRoot, placeFor, knownFolder, folderKind, gitFolder, plainFolder, folderName,' +
  ' currentBranch, placeChoice, baseCandidates, freshBaseCandidates, setBaseChoice, isolationFor,' +
  ' baseLists, baseChosen})', env);

const states = ['loading', 'none', 'ready'];
const kinds = ['git', 'plain', 'none', 'loading'];
const choices = ['folder', 'worktree', 'copy'];
function code(table, value) {
  const index = table.indexOf(value);
  assert(index >= 0, 'Unexpected oracle value ' + value);
  return index;
}

function putFolder(state, status) {
  if (state === 0) folderMemo.set(path, {state: 'loading'});
  if (state === 1) folderMemo.set(path, {state: 'done', value: null, at: 0});
  if (state === 2) app.snapshot = {folderStatus: {[path]: status}};
}

function putKind(kind) {
  putFolder([2, 2, 1, 0][kind], kind === 0 ? {branch: 'main'} : {});
}

async function judge([op, ...args]) {
  app.snapshot = undefined;
  folderMemo.clear();
  api.baseLists.clear();
  api.baseChosen.clear();
  chatFolderHereChosen.clear();
  supports = false;
  saved = undefined;
  folderLookups = baseLookups = 0;
  switch (op) {
    case 'root': {
      const [host, candidate, root, hasProject] = args;
      supports = host;
      app.snapshot = {
        workspace: {path: root || undefined},
        projects: hasProject ? [{path: candidate}] : [{path: '/other-project'}],
      };
      return +api.chatFolderRoot(candidate);
    }
    case 'place': {
      const [isRoot, here] = args;
      supports = isRoot;
      app.snapshot = {workspace: {path}, projects: []};
      if (here) chatFolderHereChosen.add(path);
      const result = code([undefined, 'here'], api.placeFor(path));
      assert.equal(chatFolderHereChosen.size, 0);
      return result;
    }
    case 'known': {
      const [snap, empty, memo, refreshing, hasValue, age] = args;
      const candidate = empty ? '' : path;
      if (snap) app.snapshot = {folderStatus: {[candidate]: {}}};
      if (memo) folderMemo.set(candidate, {
        state: memo === 1 ? 'loading' : 'done', value: hasValue ? {} : null,
        refreshing, at: -age,
      });
      return [code(states, api.knownFolder(candidate).state), folderLookups];
    }
    case 'kind': {
      const [state, missing, worktree, branch, commit] = args;
      putFolder(state, {missing, worktree, branch, commit});
      return code(kinds, api.folderKind(path));
    }
    case 'git':
    case 'plain':
      putKind(args[0]);
      return +(op === 'git' ? api.gitFolder(path) : api.plainFolder(path));
    case 'name': {
      const [text] = args;
      const name = api.folderName(text);
      const endOfPrefix = text.lastIndexOf(name);
      assert(endOfPrefix >= 0);
      const start = Buffer.byteLength(text.slice(0, endOfPrefix));
      return [start, start + Buffer.byteLength(name)];
    }
    case 'branch': {
      const [state, branch, commit] = args;
      putFolder(state, {branch: branch ?? undefined, commit: commit ?? undefined});
      const actual = api.currentBranch(path);
      // Tags distinguish equal strings and present empty strings from absence.
      putFolder(state, {
        branch: branch === null ? undefined : 'branch',
        commit: commit === null ? undefined : 'commit',
      });
      const selected = code(['branch', 'commit', ''], api.currentBranch(path));
      assert.equal(actual, [branch, commit, ''][selected]);
      return selected;
    }
    case 'choose':
      saved = args[0] === 0 ? undefined : choices[args[0]];
      putKind(args[1]);
      return code(choices, api.placeChoice(path));
    case 'stale':
    case 'fresh': {
      const [known, loading, age] = args;
      if (known) api.baseLists.set(path, {at: -age, names: [], loading: loading || undefined});
      if (op === 'stale') {
        api.baseCandidates(path);
        return baseLookups;
      }
      await api.freshBaseCandidates(path);
      return +(baseLookups === 0);
    }
    case 'base': {
      const [name, current] = args;
      putFolder(2, {branch: current});
      api.baseChosen.set(path, 'old');
      api.setBaseChoice(path, name);
      if (!api.baseChosen.has(path)) return 0;
      assert.equal(api.baseChosen.get(path), name);
      return 1;
    }
    case 'isolate': {
      const [isRoot, choice, nonempty, listed] = args;
      const base = nonempty ? 'base' : '';
      putKind(choice === 2 ? 1 : 0);
      supports = isRoot;
      app.snapshot = {...app.snapshot, workspace: {path}, projects: []};
      saved = choices[choice];
      api.baseChosen.set(path, base);
      api.baseLists.set(path, {names: listed ? [base] : ['other']});
      const value = api.isolationFor(path);
      if (value?.base !== undefined) assert.equal(value.base, base);
      return [code([undefined, 'copy', 'worktree'], value?.kind), +(value?.base !== undefined)];
    }
    default:
      throw new Error('Unknown case ' + op);
  }
}

const results = [];
for (const args of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  results.push(String(await judge(args)));
}
console.log(JSON.stringify(results));
