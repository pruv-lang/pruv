// LMAP-O. Execute whole-line cuts from the pinned Lair copy with host stand-ins.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [dir, casesPath, mode] = process.argv.slice(2);
const source = path => readFileSync(join(dir, path), 'utf8').split('\n');
const lines = source('src/desktop/browser/tab-copy.ts');
const cut = (first, last) => lines.slice(first - 1, last).join('\n');
const pieces = [cut(77, 86), cut(111, 119), cut(152, 156), cut(159, 175),
  cut(186, 186), cut(192, 192), cut(196, 206), cut(212, 220), cut(222, 227), cut(229, 256)];

function constants(path, names) {
  const declarations = source(path);
  return names.map(name => {
    const hits = declarations.filter(line => line.startsWith('export const ' + name + ' = '));
    assert.equal(hits.length, 1, name);
    return hits[0].slice(7);
  }).join('\n');
}

if (mode === '--print-cuts') {
  process.stdout.write(JSON.stringify(pieces));
  process.exit(0);
}

const [bodyCut, projectCut, accessCut, readCut, retryCut, usableCut, textCut, rememberCut, pruneCut, checkCut] = pieces;
const limits = constants('src/desktop/browser/read-limits.ts',
  ['COPY_BODY_BYTES', 'COPY_TABLE_PER_SESSION', 'COPY_TABLE_SESSIONS', 'COPY_CHECK_COUNT', 'COPY_CHECK_MS']);
const attachments = constants('src/shared/session-run.ts', ['ATTACHMENTS_PER_REQUEST']);
const folderNames = constants('src/shared/no-folder-names.ts', ['NO_FOLDER_CHATS_DIR', 'NO_FOLDER_LEGACY_DIR']);
const target = Symbol('target');
const api = eval(stripTypeScriptTypes('((target) => {\n' + [limits, attachments, folderNames, [
  'const redactText = s => s, redactSecretText = (_, s) => s;',
  'const RT = { copyUnreadFrame: 0 }, engineText = () => s => s;',
  'const browserTargetOf = () => ({key: target});',
  'const tabMissingError = () => new Error("missing");',
  'const WireError = Error, wire = s => s.split(".").at(-1), t = s => s;',
  'const copyState = view => view.now();',
  'const secretRevision = owner => owner.revision, unknownSecretNodes = owner => owner.unknown;',
  'const secretCaptureState = () => false, parseMarkdownRead = x => x;',
  'const withTimeout = x => x, markdownScript = x => x, oneLine = x => x, hashOf = x => x;',
  bodyCut, projectCut.replace(/^export /, ''), accessCut, readCut,
  // Isolate the guard of the exact loop, keeping its original condition.
  'const readAgain = (attempt, done) => ' + retryCut.match(/; (.+); attempt\+\+/)[1] + ';',
  'function isUsable(state, sessionId) {', usableCut, 'return usable; }',
  'function copyText(a, usable, body) {',
  'const RT = Object.fromEntries(["copyTitle","copyTab","copyUsable","copyReadOnly","copyUrl","copyPageTitle","copyAt","mdNotInstruction","mdEmpty","copyCut"].map((key, i) => [key, i]));',
  'const say = i => [1,4,5,6].includes(i) ? () => a[i] : a[i];',
  'const view = {id:""}, url = "", title = "", clock = () => ({toISOString: () => ""});',
  textCut, 'return text; }',
  'function copies(table) { const deps = {redactUrl: x => x}; return {',
  rememberCut, pruneCut, checkCut, '}; }',
  'function checkFrom(table, initialHashed) { const deps = {redactUrl: x => x}; return {',
  checkCut.replace('let hashed = 0;', 'let hashed = initialHashed;'), '}; }',
  'return { bodyOf, projectKeyOf, access, readOnce, readAgain, isUsable, copyText, copies, checkFrom,',
  '  caps: [COPY_BODY_BYTES, COPY_TABLE_PER_SESSION, COPY_TABLE_SESSIONS, COPY_CHECK_COUNT, ATTACHMENTS_PER_REQUEST] };',
].join('\n')].join('\n') + '\n})', { mode: 'strip' }))(target);
assert.deepEqual(api.caps, [65536, 32, 50, 5, 16]);

const x = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const ns = a => [a.length, ...a];
const ss = a => ns(a.map(x));
const base = { closed: false, suspended: false, doc: 0, restoreGen: 0, url: 'u', title: 't', projectKey: 'p' };
const read = (text = '') => ({ text, unread: [], truncated: false });

async function verdict(fn, codes) {
  try {
    return (await fn()) === null ? codes.retry : 0;
  } catch (err) {
    if (!Object.hasOwn(codes, err.message)) throw err;
    return codes[err.message];
  }
}

async function checked(flags, reads, hashed = 0, isolated = false) {
  const mine = new Map();
  const views = new Map();
  const ids = flags.map((_, i) => 'a' + i);
  const calls = new Set();
  ids.forEach((id, i) => {
    const f = flags[i];
    if (!(f & 1)) return;
    mine.set(id, { ...base, tabId: id, hash: 'same', language: 'en' });
    const state = {
      ...base, closed: !!(f & 2), suspended: !!(f & 128),
      ownerSessionId: f & 4 ? 'other' : '',
      doc: +(!!(f & 8)), restoreGen: +(!!(f & 16)),
      url: f & 32 ? 'changed' : base.url, title: f & 64 ? 'changed' : base.title,
    };
    views.set(id, {
      now: () => reads[i] === 0 && calls.has(id) ? { ...state, doc: state.doc + 1 } : state,
      run: async () => {
        calls.add(id);
        if (reads[i] === 3) throw new Error('read failure');
        return read(reads[i] === 1 ? 'same' : 'different');
      },
    });
  });
  const table = new Map([['s', mine]]);
  const copies = isolated ? api.checkFrom(table, hashed) : api.copies(table);
  const result = await copies.check(id => views.get(id), 's', ids);
  const states = { closed: 0, unknown: 1, changed: 2, same: 3 };
  return ids.slice(0, api.caps[4]).map(id => isolated && calls.has(id) ? 4 : states[result[id]?.state] ?? -1);
}

function remember(table, id, session) {
  const sessions = [...table.keys()];
  const entries = [...(table.get(session)?.keys() ?? [])];
  const ei = entries.indexOf(id);
  const si = sessions.indexOf(session);
  api.copies(table).remember(id, { sessionId: session });
  return [ei, entries.length + +(ei < 0) - (table.get(session)?.size ?? 0),
    si, sessions.length + +(si < 0) - table.size];
}

function applyShadow(table, id, session, plan) {
  const [ei, ed, si, sd] = plan;
  const entries = table.find(([key]) => key === session)?.[1].slice() ?? [];
  if (ei >= 0) entries.splice(ei, 1);
  entries.push(id);
  entries.splice(0, ed);
  if (si >= 0) table.splice(si, 1);
  table.push([session, entries]);
  table.splice(0, sd);
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const replay = mode ? JSON.parse(readFileSync(mode, 'utf8')) : null;
for (const [index, [kind, ...a]] of cases.entries()) {
  let input = a, result;
  switch (kind) {
    case 'K': result = api.caps.join(','); break;
    case 'B': {
      const [lines, truncated] = a;
      const b = api.bodyOf({ text: lines[0] ?? '', unread: lines.slice(1), truncated }, 'en');
      input = [+truncated, ...ss(lines)];
      result = [+b.cut, x(b.text)].join(',');
      break;
    }
    case 'P': {
      const [folder, noFolder, paths] = a;
      input = [x(folder), noFolder, ...ss(paths)];
      result = +(api.projectKeyOf(folder, { projects: paths.map(path => ({path})), worktrees: [] },
        noFolder === -1 ? undefined : !!noFolder) === target);
      break;
    }
    case 'A': {
      const [closed, owner, projectEq] = a;
      input = [closed, +!!owner, +(owner === 's'), projectEq];
      result = await verdict(() => api.access({ closed, ownerSessionId: owner, projectKey: projectEq ? 'p' : '' }, 's', 'p'),
        { missing: 1, otherSession: 2, otherProject: 3 });
      break;
    }
    case 'E': {
      const [unknown, closed, suspended] = a;
      result = await verdict(() => api.readOnce({ secretOwner: { unknown }, now: () => ({ ...base, closed, suspended }),
        run: async () => read() }, 'en', 1), { unreadable: 1, missing: 2 });
      break;
    }
    case 'V': {
      const [parsed, changed, closed, suspended, docEq, genEq] = a;
      const owner = { revision: 0 };
      let sampled = false;
      const view = { secretOwner: owner, now() {
        if (!sampled) { sampled = true; return base; }
        return { ...base, closed, suspended, doc: +!docEq, restoreGen: +!genEq };
      }, async run() { owner.revision = changed; return parsed ? read() : null; } };
      result = await verdict(() => api.readOnce(view, 'en', 1), { unreadable: 1, retry: 2 });
      break;
    }
    case 'G': result = +api.readAgain(...a); break;
    case 'U': result = +api.isUsable({ ownerSessionId: a[0] ? 's' : '', sharedSessionId: a[1] ? 's' : '' }, 's'); break;
    case 'T': {
      const [usable, cut, body, ...strings] = a;
      input = [usable, cut, x(body), ...strings.map(x)];
      result = x(api.copyText(strings, usable, { text: body, cut }));
      break;
    }
    case 'M': {
      const [id, entries, sid, sessions] = a;
      const table = new Map(sessions.map(s => [s, new Map()]));
      if (table.has(sid)) table.set(sid, new Map(entries.map(e => [e, {}])));
      input = [x(id), ...ss(entries), x(sid), ...ss(sessions)];
      result = remember(table, id, sid).join(',');
      break;
    }
    case 'R': {
      const [steps] = a;
      const table = new Map(), shadow = [];
      const plans = steps.map(([id, sid]) => remember(table, id, sid).join(','));
      input = [steps.length, ...steps.flatMap(pair => pair.map(x))];
      result = plans.join('/');
      for (const lane of replay?.[index] ?? []) {
        shadow.length = 0;
        const observed = lane.split('/');
        assert.equal(observed.length, steps.length);
        steps.forEach(([id, sid], i) => applyShadow(shadow, id, sid, observed[i].split(',').map(Number)));
        assert.deepEqual(shadow, [...table].map(([sid, entries]) => [sid, [...entries.keys()]]));
      }
      break;
    }
    case 'D': {
      const [entries, keep] = a;
      const mine = new Map(entries.map(e => [e, {}]));
      const table = new Map([['s', mine]]);
      api.copies(table).prune('s', new Set(keep));
      input = [...ss(entries), ...ss(keep)];
      result = [+!table.has('s'), ...entries.flatMap((e, i) => mine.has(e) ? [] : [i])].join(',');
      break;
    }
    case 'I': result = (await checked([a[0]], [1], a[1], true))[0]; break;
    case 'S': result = (await checked([1], a))[0]; break;
    case 'C':
      input = [...ns(a[0]), ...ns(a[1])];
      result = (await checked(...a)).join(',');
      break;
    default: throw new Error('unknown case ' + kind);
  }
  if (!replay) process.stdout.write(result + '\t' + result + '\t' + [kind, ...input].join(' ') + '\n');
}
