// LMAP-EO output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>\t<kd>\t<aux>` line per
// case. run.py's lair copy holds Lair 590e20c4 src/backend/path-compare.ts and project-relocate/map.ts as written (`.ts`
// added to relative imports), and relocrows.ts: lines 36-286 of src/backend/store-relocate.ts (`type Json` through
// relocateRows, pinned by sha256) after a preamble standing in for the imports (WireError / wire, withinPath) and
// followed by an export line for the private pieces (mapText, mapPathItems, needles, narrow, insideKey, moveKeys).
// spec_relocrows.ts is the same block with the spec withinPath of README.md KD-1 (both sides absolute); the spec map is
// createPathMap for an absolute `from` and the identity otherwise. relocateRows runs on a fake DatabaseSync that answers
// exactly the statements the block prepares (the narrowed SELECTs of rewriteRecords / turns / delegations / compactions
// return no row: those rows are judged through the exported map functions). The judge runs as linux with cwd '/'.
//
// Outputs per case kind (texts are `x` + UTF-8 hex, `~` = none, lists comma-joined or `_`):
//   T  mapText                      -> new text or ~
//   I  mapPathItems / resultFiles   -> <changed 0/1>|<paths after>
//   U  mapTurnPaths                 -> changed-field mask (1 key, 2 dir, 4 attachments, 8 resultFiles, 16 documents)
//   D  mapDelegationPaths           -> mask (1 root, 2 attempts)
//   H  mapSessionHead               -> <projectPath, root, path present>|<pendingAttachments paths>
//   N  needles / narrow             -> <needles>|<sql>          aux = <nfc>|<nfd> of from
//   K  insideKey / moveKeys         -> <inside 0/1>|<key after moveKeys>
//   S  project_sources              -> per row: new path or ~
//   P  project id check             -> 0 / 1 (mismatch thrown)
//   R  worktree_settings / checkpoints / checkpoint_gaps -> <throw code>|<moving keys>   aux = <next_exists>|<record_bad>
//   G  ruleTargets                  -> 0 untouched, 1 set, 2 delete, 3 JSON.parse error, 4 unreadable row
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join, isAbsolute } from 'node:path';

Object.defineProperty(process, 'platform', { value: 'linux', configurable: true });
process.chdir('/');
const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('relocrows.ts');
const spec = await load('spec_relocrows.ts');
const { createPathMap } = await load('src/backend/project-relocate/map.ts');

const hx = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const lst = xs => (xs.length ? xs.join(',') : '_');
const opt = v => (v === undefined ? '~' : hx(v));
const maps = {
  ts: (from, to) => createPathMap(from, to),
  spec: (from, to) => (isAbsolute(from) ? createPathMap(from, to) : p => p),
};

// item lists: mode 0 an object with a string path and another mode (or none), 1 mode 'copy', 2 the rest
function items(c) {
  return c.paths.map((p, k) => {
    const m = c.modes[k], v = c.shapes[k];
    if (m === 0) return v === 0 ? { path: p } : { path: p, mode: v === 1 ? 'reference' : 'link' };
    if (m === 1) return { path: p, mode: 'copy' };
    return [p, null, 7, { mode: 'reference', path: 7 }, { mode: 'copy' }, { name: p }][v % 6];
  });
}
const pathsAfter = (c, list) => list.map((it, k) => (it && typeof it === 'object' && typeof it.path === 'string' ? it.path : c.paths[k]));

const RECORD = { obj: '{"a":1}', arr: '[1]', null: 'null', num: '3', bad: '{' };
const writers = { project() {}, session() {}, folder() {}, worktree() {}, settings() {} };

function fakeDb(c, log) {
  const t = {
    sources: (c.sources || []).map(s => ({ id: s.id, record: s.record })),
    settings: (c.settings || []).map(r => ({ source_root: r.key, record: RECORD[r.rec] })),
    checkpoints: (c.checkpoints || []).map((r, k) => ({ seq: k + 1, key: r.key, record: RECORD[r.rec] })),
    gaps: (c.gaps || []).map(r => ({ key: r.key })),
    browser: { browser_origins: [...(c.keys || [])], browser_action_grants: [], browser_risk_modes: [] },
    app: c.app === undefined ? undefined : { record: RECORD[c.app] },
  };
  log.t = t;
  const ask = hit => { log.asks.push(hit ? 1 : 0); return hit ? { 1: 1 } : undefined; };
  const stmt = sql => {
    let m;
    if (sql === 'SELECT id, record FROM project_sources WHERE project_id=?') return { all: () => t.sources };
    if (sql === 'UPDATE project_sources SET record=? WHERE project_id=? AND id=?') return { run: (r, _p, id) => { log.sources[id] = r; } };
    if (sql === 'SELECT source_root, record FROM worktree_settings') return { all: () => t.settings.map(r => ({ ...r })) };
    if (sql === 'SELECT 1 FROM worktree_settings WHERE source_root=?') return { get: k => ask(t.settings.some(r => r.source_root === k)) };
    if (sql === 'DELETE FROM worktree_settings WHERE source_root=?') return { run: k => { t.settings = t.settings.filter(r => r.source_root !== k); } };
    if (sql === 'INSERT INTO worktree_settings (source_root, record) VALUES (?, ?)') return { run: (k, r) => { t.settings.push({ source_root: k, record: r }); } };
    if (sql === 'SELECT DISTINCT key FROM checkpoints') return { all: () => [...new Set(t.checkpoints.map(r => r.key))].map(key => ({ key })) };
    if (sql === 'SELECT 1 FROM checkpoints WHERE key=? LIMIT 1') return { get: k => ask(t.checkpoints.some(r => r.key === k)) };
    if (sql === 'SELECT seq, record FROM checkpoints WHERE key=?') return { all: k => t.checkpoints.filter(r => r.key === k).map(r => ({ ...r })) };
    if (sql === 'UPDATE checkpoints SET key=?, record=? WHERE seq=?') return { run: (k, r, s) => { const row = t.checkpoints.find(x => x.seq === s); row.key = k; row.record = r; } };
    if (sql === 'SELECT key FROM checkpoint_gaps') return { all: () => t.gaps.map(r => ({ ...r })) };
    if (sql === 'SELECT 1 FROM checkpoint_gaps WHERE key=?') return { get: k => ask(t.gaps.some(r => r.key === k)) };
    if (sql === 'UPDATE checkpoint_gaps SET key=? WHERE key=?') return { run: (n, k) => { for (const r of t.gaps) if (r.key === k) r.key = n; } };
    if ((m = /^SELECT DISTINCT (\w+) AS key FROM (\w+)$/.exec(sql))) return { all: () => [...new Set(t.browser[m[2]])].map(key => ({ key })) };
    if ((m = /^UPDATE OR IGNORE (\w+) SET (\w+)=\? WHERE \2=\?$/.exec(sql))) {
      const tb = m[1];
      return { run: (n, k) => { if (!t.browser[tb].includes(n)) t.browser[tb] = t.browser[tb].map(x => (x === k ? n : x)); } };
    }
    if ((m = /^DELETE FROM (browser_\w+) WHERE (\w+)=\?$/.exec(sql))) {
      const tb = m[1];
      return { run: k => { t.browser[tb] = t.browser[tb].filter(x => x !== k); } };
    }
    if (sql === 'SELECT record FROM app_settings WHERE id=1') return { get: () => t.app };
    if (sql === 'UPDATE app_settings SET record=? WHERE id=1') return { run: r => { log.app = r; } };
    if (/^SELECT .* WHERE .*instr\(lower\(record\), lower\(\?\)\) > 0/.test(sql)) return { all: () => [] };
    if (/^UPDATE (schedules|restore_ops|github_prs|github_pr_creates|turns|delegations|session_compactions) /.test(sql)) return { run: () => {} };
    throw new Error(`judge: unexpected sql ${sql}`);
  };
  return { prepare: stmt };
}

function rows(mod, map, c) {
  const log = { asks: [], sources: {}, app: undefined };
  const input = {
    projectId: c.pid ?? 'P1', from: c.from, to: c.to, map, sessions: [], folders: [], worktrees: [],
    project: { id: c.projectId ?? 'P1' },
  };
  if (c.rule !== undefined) input.settingsRuleTargets = Object.fromEntries(Array.from({ length: c.rule }, (_, k) => [`/k${k}`, k]));
  let code = 0, err;
  try { mod.relocateRows(fakeDb(c, log), input, writers); } catch (e) { err = e; }
  if (err) {
    if (err instanceof mod.WireError) code = { 'wireWork.relocate.settingsConflict': 1, 'wireWork.relocate.archiveConflict': 2 }[err.key];
    else if (/^relocate: unreadable (worktree_settings|checkpoints) row/.test(err.message)) code = 3;
    else if (err.message === 'relocate: unreadable app_settings row') code = 4;
    else if (err.message === 'relocate: project id mismatch') code = 5;
    else if (err instanceof SyntaxError) code = 6;
    else throw err;
  }
  return { code, log };
}

function judge(mod, map, c) {
  const M = map(c.from, c.to);
  switch (c.k) {
    case 'T': { const o = { v: c.value }; return mod.mapText(o, 'v', M) ? hx(o.v) : '~'; }
    case 'I': {
      const list = items(c);
      let changed;
      if (c.keep) {
        changed = mod.mapPathItems(list, M);
        const again = items(c);
        if (mod.mapCompactionPaths({ restart: { documents: again } }, M) !== changed) throw new Error('judge: compaction != items');
      } else {
        changed = mod.mapTurnPaths({ resultFiles: list }, M);
      }
      return `${changed ? 1 : 0}|${lst(pathsAfter(c, list).map(hx))}`;
    }
    case 'U': {
      const turn = {};
      if (c.cp) {
        turn.checkpoint = {};
        if (c.key !== null) turn.checkpoint.key = c.key;
        if (c.dir !== null) turn.checkpoint.dir = c.dir;
      }
      if (c.att) turn.attachments = items(c.att);
      if (c.files) turn.resultFiles = items(c.files);
      if (c.docs) turn.restartAsk = { documents: items(c.docs) };
      const before = JSON.stringify;
      const k0 = before(turn.checkpoint?.key), d0 = before(turn.checkpoint?.dir), a0 = before(turn.attachments);
      const f0 = before(turn.resultFiles), r0 = before(turn.restartAsk);
      const changed = mod.mapTurnPaths(turn, M);
      const mask = (before(turn.checkpoint?.key) !== k0 ? 1 : 0) | (before(turn.checkpoint?.dir) !== d0 ? 2 : 0) |
        (before(turn.attachments) !== a0 ? 4 : 0) | (before(turn.resultFiles) !== f0 ? 8 : 0) | (before(turn.restartAsk) !== r0 ? 16 : 0);
      if (changed !== (mask !== 0)) throw new Error('judge: turn changed flag');
      return String(mask);
    }
    case 'D': {
      const item = {};
      if (c.write) {
        item.write = {};
        if (c.root !== null) item.write.root = c.root;
        if (c.dirs) item.write.attempts = c.dirs.paths.map((p, k) => {
          const m = c.dirs.modes[k], v = c.dirs.shapes[k];
          if (m === 0) return { place: { dir: p } };
          return [p, { place: p }, { place: { dir: 3 } }, { other: p }][v % 4];
        });
      }
      const r0 = JSON.stringify(item.write?.root), a0 = JSON.stringify(item.write?.attempts);
      const changed = mod.mapDelegationPaths(item, M);
      const mask = (JSON.stringify(item.write?.root) !== r0 ? 1 : 0) | (JSON.stringify(item.write?.attempts) !== a0 ? 2 : 0);
      if (changed !== (mask !== 0)) throw new Error('judge: delegation changed flag');
      return String(mask);
    }
    case 'H': {
      const s = { id: 's', projectPath: c.pp };
      if (c.folder) { s.chatFolder = { root: c.root }; if (c.path !== null) s.chatFolder.path = c.path; }
      if (c.pend) s.pendingAttachments = c.pend.paths.map((p, k) => ({ path: p, mode: c.pend.modes[k] === 1 ? 'copy' : 'reference' }));
      const h = mod.mapSessionHead(s, M);
      const heads = [h.projectPath];
      if (h.chatFolder) { heads.push(h.chatFolder.root); if ('path' in h.chatFolder) heads.push(h.chatFolder.path); }
      return `${lst(heads.map(hx))}|${lst((h.pendingAttachments || []).map(a => hx(a.path)))}`;
    }
    case 'N': { const n = mod.narrow(c.from); return `${lst(mod.needles(c.from).map(hx))}|${hx(n.sql)}`; }
    case 'K': {
      const log = { asks: [], sources: {} };
      const db = fakeDb({ keys: [c.key] }, log);
      mod.moveKeys(db, 'browser_origins', 'project_key', c.from, M);
      return `${mod.insideKey(c.from, c.key) ? 1 : 0}|${lst(log.t.browser.browser_origins.map(hx))}`;
    }
    case 'S': {
      const { code, log } = rows(mod, M, c);
      if (code) throw new Error('judge: sources threw');
      return lst(c.sources.map(s => (s.id in log.sources ? hx(JSON.parse(log.sources[s.id]).path) : '~')));
    }
    case 'P': return String(rows(mod, M, c).code === 5 ? 1 : 0);
    case 'R': {
      const { code } = rows(mod, M, c);
      return `${code}|${moving(mod, M, c).length}`;
    }
    case 'G': {
      const { code, log } = rows(mod, M, c);
      if (code === 6) return '3';
      if (code === 4) return '4';
      if (code) throw new Error('judge: rule threw ' + code);
      return log.app === undefined ? '0' : 'ruleTargets' in JSON.parse(log.app) ? '1' : '2';
    }
    default: throw new Error(`bad case ${c.k}`);
  }
}

// The moving keys of an R case in the loop's order (insideKey, then map(key) !== key), with their record states.
function moving(mod, M, c) {
  const rowsOf = c.table === 0 ? c.settings : c.table === 1 ? c.checkpoints : c.gaps;
  const keys = c.table === 1 ? [...new Set(rowsOf.map(r => r.key))] : rowsOf.map(r => r.key);
  return keys.filter(k => mod.insideKey(c.from, k) && M(k) !== k)
    .map(k => (rowsOf.some(r => r.key === k && c.table !== 2 && r.rec !== 'obj') ? 1 : 0));
}

function aux(mod, map, c) {
  if (c.k === 'N') return `${hx(c.from.normalize('NFC'))}|${hx(c.from.normalize('NFD'))}`;
  if (c.k !== 'R') return '-';
  const M = map(c.from, c.to);
  const bad = moving(mod, M, c);
  const { log } = rows(mod, M, c);
  const asks = bad.map((_, k) => log.asks[k] ?? 0);
  return `${lst(asks.map(String))}|${lst(bad.map(String))}`;
}

const relative = c => [c.from, c.key, c.value].some(v => typeof v === 'string' && !isAbsolute(v)) ||
  [c.settings, c.checkpoints, c.gaps].some(rs => (rs || []).some(r => !isAbsolute(r.key)));

for (const c of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  const a = judge(ts, maps.ts, c), b = judge(spec, maps.spec, c);
  const kd = a === b ? '-' : relative(c) ? 'KD-1' : 'UNEXPLAINED';
  process.stdout.write(`${a}\t${b}\t${kd}\t${aux(spec, maps.spec, c)}\n`);
}
