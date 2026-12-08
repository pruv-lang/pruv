// LMAP-TY output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>\t<row>\t<aux>` line per case.
// run.py's lair copy holds the exact source blocks of Lair 5144fa1c7 transfer/sessions.ts (iso, convert, DelegationTextRow, textsFor,
// tagColor, tagFor, appendTo, applySessions, createdTurns, undoSessions) and transfer/pane-sets.ts (read, isObject, panesOf, remapped,
// applyPaneSets, undoPaneSets), each after a preamble standing in for the imports and the host calls (sha256 sums are checked by
// run.py). The spec column equals the TS column (this port has no KD). Texts are `x` + UTF-8 hex, lists comma-joined or `_`.
//   T convert        -> turns;delegations         turn = id^plan^revise^auto^delivery^children   delegation = id^turn^delivered^corrected^retry^followup
//   X textsFor       -> row;...                   row = id^record^result^partial^task
//   G tagFor         -> - | x<id>
//   A applySessions  -> ERR:<code> | row;...|#counts|undo|changed|parents
//   D appendTo       -> ERR:<code> | false | true|turns|delegations|texts
//   U undoSessions   -> ERR:<code> | ops|restored,sessions
//   R remapped       -> x<name>|x<panes json>;...
//   L applyPaneSets  -> ERR:<code> | rows|#counts|undo|sets
//   S undoPaneSets   -> removed|n|deleted
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';
import { readFileSync } from 'node:fs';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const sx = await load('sessions_ts.ts');
const ap = await load('apply_ts.ts');
const pn = await load('panes_ts.ts');
const cases = JSON.parse(readFileSync(casesPath, 'utf8'));

const hx = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const hu = s => 'x' + Array.from({ length: s.length }, (_, i) => s.charCodeAt(i).toString(16).padStart(4, '0')).join('');
const lst = xs => (xs.length ? xs.join(',') : '_');
const opt = v => (v === undefined || v === null ? '-' : hx(String(v)));

function turnOf(t) {
  const o = { id: t.id };
  if (t.plan !== null) o.planOf = t.plan;
  if (t.revise !== null) o.reviseOf = t.revise;
  if (t.auto !== null) o.autoContinue = { of: t.auto, extra: 1 };
  if (t.deliv !== null) o.delivery = { delegationIds: [...t.deliv], ...(t.child !== null ? { childIds: [...t.child] } : {}) };
  return o;
}
function delOf(d) {
  const o = { id: d.id, turnId: d.turn };
  if (d.delivered !== null) o.deliveredTurnId = d.delivered;
  if (d.corrected !== null) o.correctionDeliveredTurnId = d.corrected;
  if (d.retry !== null) o.retryOf = d.retry;
  if (d.followup !== null) o.followupOf = d.followup;
  return o;
}
const showTurn = t => [hx(t.id), opt(t.planOf), opt(t.reviseOf), t.autoContinue ? hx(t.autoContinue.of) : '-',
  t.delivery ? lst(t.delivery.delegationIds.map(hx)) : '-', t.delivery && t.delivery.childIds ? lst(t.delivery.childIds.map(hx)) : '-'].join('^');
const showDel = d => [hx(d.id), hx(d.turnId), opt(d.deliveredTurnId), opt(d.correctionDeliveredTurnId), opt(d.retryOf), opt(d.followupOf)].join('^');
const showConv = r => r.turns.map(showTurn).join(';') + '|' + r.delegations.map(showDel).join(';');
const sourceOf = c => ({ turns: c.turns.map(turnOf), delegations: c.dels.map(delOf) });

function convertCase(c) {
  const src = sourceOf(c);
  const r = sx.convert('/d', c.local, src, c.pickT.map(i => src.turns[i]), c.pickD.map(i => src.delegations[i]));
  return showConv(r);
}

function textsCase(c) {
  const source = { delegationTexts: c.texts.map(t => {
    const o = { delegationId: t.id };
    if (t.result !== null) o.result = t.result;
    if (t.partial !== null) o.partialResult = t.partial;
    if (t.task !== null) o.task = t.task;
    return o;
  }) };
  const rows = sx.textsFor(source, c.local, new Set(c.included));
  return rows.map(r => [hx(r.delegationId), r.record ? 1 : 0, opt(r.record?.result), opt(r.record?.partialResult), opt(r.task)].join('^')).join(';');
}

function tagCase(c) {
  const deps = { tagIdFor: (n, col) => { if (c.throws) throw new Error('x'); return `T|${n}|${col}`; } };
  const r = sx.tagFor(deps, c.tag === null ? undefined : { name: c.tag.name, ...(c.tag.color !== null ? { color: c.tag.color } : {}) });
  return r === undefined ? '-' : hu(r);
}

function applyInput(c) {
  const sources = c.sources.map(s => ({ sourceId: s.sourceId, ...(s.parent !== null ? { parentSourceId: s.parent } : {}) }));
  const items = c.items.map(i => ({ key: i.key, itemKind: i.key.startsWith('paneSet:') ? 'paneSet' : 'session', defaultChoice: i.def, copyTitle: 'ct', ...(i.existing !== null ? { existing: { id: i.existing } } : {}) }));
  const selected = new Map(c.items.filter(i => i.sel !== null).map(i => [i.key, i.sel]));
  const result = { counts: { skip: 0, append: 0, create: 0, copy: 0 }, items: [], undoId: undefined };
  const changed = [];
  const input = { deps: { projects: () => c.projects.map(id => ({ id })) }, manifest: { sessions: sources, paneSets: c.paneSets ?? [], source: { computerId: 'pc', sentAt: 1 } },
    items, selected, projectTarget: c.projectTarget, undoId: 'U', result, changed: id => changed.push(id), paneSets: null, store: { transfer: null } };
  return { input, result, changed };
}
const showApply = (result, changed, calls) => result.items.map(i => [hx(i.key), i.choice, opt(i.localId), i.errorCode ?? '-'].join('|')).join(';')
  + '|#' + ['skip', 'append', 'create', 'copy'].map(k => result.counts[k]).join(',') + '|' + (result.undoId ? 1 : 0) + '|' + lst(changed.map(hx)) + '|' + lst(calls.map(p => (p === undefined ? '-' : hx(p))));

function applyCase(c) {
  const { input, result, changed } = applyInput(c);
  ap.setPlan(c.outcomes);
  try { ap.applySessions(input); } catch (e) { return 'ERR:' + e.message; }
  return showApply(result, changed, ap.calls());
}

function appendCase(c) {
  const src = { sourceId: 's', turns: c.turns.map(turnOf), delegations: c.dels.map(delOf), delegationTexts: c.texts.map(t => {
    const o = { delegationId: t.id };
    if (t.result !== null) o.result = t.result;
    if (t.partial !== null) o.partialResult = t.partial;
    if (t.task !== null) o.task = t.task;
    return o;
  }), attachments: [] };
  const local = { id: c.local, turns: [], delegations: c.localDels.map(id => ({ id })) };
  const out = { turns: [], dels: [], texts: [] };
  const deps = { session: id => (c.missing ? undefined : local), busy: () => c.busy, commitSession: (id, fn) => { const next = { turns: [], delegations: [...local.delegations] }; fn(next); out.turns = next.turns; out.dels = next.delegations.slice(local.delegations.length); } };
  const store = { directory: '/d', putDelegationTexts: (_id, rows) => { out.texts = rows; }, transfer: { transaction: f => f(), putOrigin() {}, putUndo() {} } };
  const input = { store, deps, manifest: { source: { computerId: 'pc', sentAt: 1 } }, undoId: 'U' };
  sx.setUnreceived(new Set(c.newTurns));
  let r;
  try { r = sx.appendTo(input, src, c.local, 5); } catch (e) { return 'ERR:' + e.message; }
  if (!r) return 'false';
  return 'true|' + showConv({ turns: out.turns, delegations: out.dels }) + '|' + lst(out.texts.map(t => hx(t.delegationId)));
}

function undoCase(c) {
  const local = new Map(c.sessions.map(s => [s.id, { id: s.id, busy: s.busy, turns: s.turns.map(id => ({ id })), delegations: s.turns.map(id => ({ id: 'd' + id, turnId: id })) }]));
  const ops = [];
  const deps = { session: id => local.get(id), busy: id => local.get(id)?.busy ?? false,
    commitSession: (id, fn) => { const next = local.get(id); fn(next); ops.push(`commit:${hx(id)}:${lst(next.turns.map(t => hx(t.id)))}:${lst(next.delegations.map(d => hx(d.turnId)))}`); },
    removeSession: id => ops.push('remove:' + hx(id)) };
  const store = { transfer: { deleteOrigin() {}, deleteUndoItem() {}, deleteSessionOrigins() {} } };
  const rows = c.rows.map(r => ({ local_kind: r.kind, local_id: r.id, record: r.record }));
  const changed = [];
  try {
    const r = ap.undoSessions(store, deps, 'U', rows, id => changed.push(id));
    return ops.join(',') + '|' + r.restored + ',' + r.sessions + '|' + lst(changed.map(hx));
  } catch (e) { return 'ERR:' + e.message; }
}

function paneObj(spec) {
  if (spec.kind === 'n') return spec.value;
  const o = {};
  if (spec.kind === 't') { o.terminal = 1; }
  if (spec.sid !== undefined) o.sessionId = spec.sid;
  if (spec.dest) o.dest = 'dd';
  o.extra = 1;
  return o;
}
const layoutOf = panes => (panes === null ? { panes: 5 } : { panes: Object.fromEntries(panes.map((p, i) => ['p' + i, paneObj(p)])) });
const showLayout = rec => JSON.stringify(rec.layout);

function remapCase(c) {
  const rec = pn.remapped({ name: c.name, layout: layoutOf(c.panes), ...(c.auto ? { auto: true } : {}) }, new Map(c.locals));
  return hu(rec.name) + '|' + hx(showLayout(rec));
}

function setsCase(c) {
  const { input, result, changed } = applyInput(c);
  ap.setPlan(c.outcomes);
  const imported = [];
  let n = 0;
  pn.setRandom(() => 'u' + n++);
  const undoFail = new Set(c.undoFail);
  let putCount = 0;
  const putUndo = (_u, kind, id) => { const i = putCount++; if (undoFail.has(i)) throw new Error('x'); };
  input.store = { transfer: { putUndo } };
  input.paneSets = req => {
    if (req.kind === 'pane-sets-import') {
      if (c.failImport) throw new Error('x');
      imported.push(...req.sets);
      return { overflow: req.sets.filter((_s, i) => c.overflow.includes(i)).map(s => ({ id: s.id })) };
    }
    return {};
  };
  input.manifest.paneSets = c.paneSets.map(s => ({ sourceId: s.sourceId, name: s.name, layout: layoutOf(s.panes), ...(s.auto ? { auto: true } : {}) }));
  ap.setPlan(c.outcomes);
  try { pn.applyPaneSets(input); } catch (e) { return 'ERR:' + e.message; }
  return showApply(result, changed, ap.calls()) + '|' + imported.map(r => hx(r.id) + '/' + hu(r.name) + '/' + hx(showLayout(r))).join(';');
}

function undoSetsCase(c) {
  const removed = [];
  const deleted = [];
  const paneSets = req => (req.kind === 'pane-sets-read' ? { sets: c.present.map(id => ({ id })) } : (removed.push(...req.removed), {}));
  const store = { transfer: { deleteUndoItem: (_u, _k, id) => deleted.push(id) } };
  const n = pn.undoPaneSets(store, paneSets, 'U', c.rows.map(r => ({ local_kind: r.kind, local_id: r.id })));
  return lst(removed.map(hx)) + '|' + n + '|' + lst(deleted.map(hx));
}

const out = [];
for (const c of cases) {
  let a;
  switch (c.k) {
    case 'T': a = convertCase(c); break;
    case 'X': a = textsCase(c); break;
    case 'G': a = tagCase(c); break;
    case 'A': a = applyCase(c); break;
    case 'D': a = appendCase(c); break;
    case 'U': a = undoCase(c); break;
    case 'R': a = remapCase(c); break;
    case 'L': a = setsCase(c); break;
    case 'S': a = undoSetsCase(c); break;
    default: throw new Error('kind ' + c.k);
  }
  out.push([a, a, '', ''].join('\t'));
}
process.stdout.write(out.join('\n') + '\n');
