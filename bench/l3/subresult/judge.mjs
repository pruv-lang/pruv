// Lair fc7754176. Evaluate consecutive source cuts without loading the service.
import { strictEqual } from 'node:assert';
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { posix } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const commit = 'fc7754176';
const file = 'src/backend/sub-sessions.ts';
const mode = process.argv[2];
const copy = process.argv[3];
const seed = Number(process.argv[4] ?? 1);
const count = Number(process.argv[5] ?? 20000);
const source = copy
  ? readFileSync(posix.join(copy, file))
  : execFileSync('git', ['-C', process.env.LAIR_REPO ?? '/Users/spica4345/Projects/lair', 'show', `${commit}:${file}`]);
const digest = createHash('sha256').update(source).digest('hex');
if (digest !== '8892a97b3c3f3cc2759fc8739a9abd729630b06235662d0c3510255838a0264c') {
  throw Error(`Expected ${file} at ${commit}`);
}
const lines = source.toString('utf8').split('\n');
function cut(first, last, starts) {
  const block = lines.slice(first - 1, last).join('\n');
  if (!block.trimStart().startsWith(starts)) throw Error(`Lair ${commit} cut changed at ${first}`);
  return block;
}
const earlier = cut(106, 109, 'function unreportedEarlier');
const changed = cut(130, 130, 'const changed =');
const clipping = cut(139, 139, 'const clip =');
const rooms = cut(142, 143, 'const room =');
const append = cut(148, 150, 'function withResult');
const drop = cut(153, 157, 'export function dropResults').replace('export function', 'function');
const origin = cut(369, 382, 'const ORIGIN_HOPS');
const place = cut(401, 432, 'export function inheritedPlace').replace('export function', 'function');
const hold = cut(572, 575, 'function holdForChainLimit');
const result = cut(112, 145, 'function resultText');
const parentLink = cut(360, 366, 'export function parentLinkFor').replace('export function', 'function');
const delivery = cut(231, 244, 'function deliveryOrigin');
const owners = cut(252, 268, 'function delegationOwners');
const start = cut(285, 317, 'export function deliveryStart').replace('export function', 'function');
const approvalNames = ['ask', 'workspace', 'full'];
const approvalLabel = a => a[0].toUpperCase() + a.slice(1);
const narrowerApproval = (a, b) => approvalNames[Math.min(approvalNames.indexOf(a), approvalNames.indexOf(b))];
const autoApproves = (a, consent) => a === 'full' || consent;
const childResultOf = (session, id) => session.childResults.find(r => r.id === id);
const undelivered = (session, id) => childResultOf(session, id).open;
const wire = x => x;
class WireError extends Error { constructor(key) { super(key); } }
const parentUnavailable = () => new WireError('Unavailable');
const wireLocal = (_, text) => text;
const SERVICE_ENGINE_TEXT = {};
const engineText = () => ({
  userAsked: 'asked', heldQueue: (n, reason) => 'held ' + n + ' ' + reason,
  failedBody: () => 'failed', stoppedBody: 'stopped', unknownBody: 'unknown',
  changesHead: () => 'changes', changesMore: n => 'more ' + n, earlierHead: 'earlier', cut: '…',
});
const CHANGES_SHOWN = 50, RESULT_LIMIT = 24000;
const { relative, isAbsolute, join, sep } = posix;
const within = (dir, path) => {
  const rest = relative(dir, path);
  return !isAbsolute(rest) && rest !== '..' && !rest.startsWith('../');
};
const samePath = (a, b) => relative(a, b) === '';
const resolved = x => x;
const pruneChildResults = x => x;
const deepest = (rows, path) => {
  let found;
  for (const row of rows) if (within(row.path ?? row.dir, path) &&
    (!found || (row.path ?? row.dir).length > (found.path ?? found.dir).length)) found = row;
  return found;
};
const policyProject = ({ projectPath }, projects) => deepest(projects.values(), projectPath);
const { unreportedEarlier, changes, clipPart, split, dropResults, originPath, inheritedPlace, holdForChainLimit, withResult, resultText, parentLinkFor, deliveryOrigin, delegationOwners, deliveryStart } =
  eval(stripTypeScriptTypes(`
    ${earlier}
    ${append}
    ${drop}
    ${origin}
    ${place}
    ${hold}
    ${result}
    ${parentLink}
    ${delivery}
    ${owners}
    ${start}
    function changes(child, turn, kind, earlier) { ${changed} return changed; }
    function clipPart(part, room, T) { ${clipping} return clip(part, room); }
    function split(head, tail, RESULT_LIMIT) {
      if (!tail.length) return [RESULT_LIMIT, 0];
      ${rooms}
      return [headRoom, room - headRoom];
    }
    ({unreportedEarlier, changes, clipPart, split, dropResults, originPath, inheritedPlace, holdForChainLimit, withResult, resultText, parentLinkFor, deliveryOrigin, delegationOwners, deliveryStart})
  `));

const opt = v => v == null ? '-' : 'x' + Buffer.from(v).toString('hex');
const pack = (xs, encode) => [xs.length, ...xs.flatMap(encode)];
const bits = xs => xs.map(Number).join('');
const flags = (...xs) => xs.map(Number);
const statuses = ['running', 'completed', 'failed', 'interrupted'];
const kinds = ['done', 'failed', 'stopped', 'unknown'];
const cases = [];
let seeded = false;
function emit(name, fields, answer, kd = '', fixture = '') {
  cases.push({name, packet: [name, ...fields].join(' '), answer, kd, fixture, seeded});
}
function earlierCase(ts, id, at) {
  const turns = ts.map(([id, status, noParentReport, completedAt]) => ({id, status: statuses[status], noParentReport, completedAt}));
  emit('earlier', [opt(id), opt(at), ...pack(ts, ([id, st, no, t]) => [opt(id), st, Number(no), opt(t)])],
    unreportedEarlier({reportedTurnId: id, reportedAt: at}, turns).map(t => turns.indexOf(t)).join(','));
}
function roomsCase(h, t, l) {
  emit('rooms', [h, t, l], split({length: h}, {length: t}, l).join(','));
}
function clipCase(part, room, cut) {
  const raw = clipPart(part, room, {cut});
  const spec = raw.toWellFormed();
  emit('clip', [opt(part), room, opt(cut)], opt(spec), raw === spec ? '' : 'KD-TK1');
}
function changedCase(k, wt, front, back) {
  const turn = paths => ({changes: paths.map(path => ({path}))});
  emit('changed', [k, Number(wt), ...pack(front, opt), ...pack(back, opt)],
    changes({worktreeId: wt ? 'w' : undefined}, turn(front), kinds[k], [turn(back)]).map(opt).join(','));
}
function appendCase(existing, added) {
  emit('append', [added, ...pack(existing ?? [], x => x)], withResult(existing, added).join(','));
}
function dropCase(ids, rows) {
  const next = {childResults: rows.map(([id, done, dropped]) =>
    ({id, deliveredTurnId: done ? 'delivered' : undefined, droppedAt: dropped ? 'old' : undefined}))};
  dropResults(next, [{delivery: ids}], 'new');
  emit('drop', [...pack(ids, opt), ...pack(rows, ([id, d, x]) => [opt(id), ...flags(d, x)])],
    bits(next.childResults.map(r => r.droppedAt === 'new')));
}
function holdCase(ids, rows) {
  const queue = rows.map(([id, delivery]) => ({id, state: 'pending', delivery}));
  const selected = holdForChainLimit(queue, ids.map(id => ({id})), 'reason', {});
  emit('hold', [...pack(ids, opt), ...pack(rows, ([id, delivery]) => [opt(id), ...pack(delivery, opt)])],
    bits(selected.map(r => r.chainHeld === true)));
}
const encodeWT = ws => pack(ws, w => [opt(w.dir), opt(w.sourceRoot), opt(w.prepRoot), opt(w.projectId)]);
const worktree = ws => p => deepest(ws, p);
function originCase(path, ws) {
  emit('origin', [opt(path), ...encodeWT(ws)], opt(originPath(path, worktree(ws))));
}
function placeCase(request, parent, path, ws, ps, folders, workRoot) {
  const known = {projects: new Map(ps.map(p => [p.id, p])), folders: new Map(folders.map(f => [f, true])),
    worktree: worktree(ws), workRoot};
  const matched = policyProject({projectPath: originPath(path, known.worktree)},
    new Map([...known.projects].filter(([, p]) => workRoot === null || !within(p.path, workRoot))));
  const ans = inheritedPlace(request, path, known, {session: () => parent});
  emit('place', [Number(request.parentSessionId !== undefined), Number(!!parent), opt(request.projectId), opt(request.folderId),
    Number(request.isolation?.kind === 'worktree'), opt(parent?.folderId), Number(folders.includes(parent?.folderId)),
    opt(parent?.projectId), opt(parent?.projectPath ?? '/'), opt(path), matched ? ps.indexOf(matched) : '-',
    ...encodeWT(ws), ...pack(ps, p => [opt(p.id), opt(p.path)])], [ans.projectId, ans.folderId].map(opt).join(','));
}

function parentCase(requested, found, temporary, parentRunAs, runAs, ai) {
  const request = {parentSessionId: requested ? 'p' : undefined, parentBy: ai ? 'ai' : undefined};
  let answer;
  try {
    const link = parentLinkFor(request, runAs, 'now', {session: () => found ? {id:'p', temporary, runAs:parentRunAs} : undefined});
    answer = link?.by === 'ai' ? 'Ai' : link ? 'User' : 'Absent';
  } catch (err) {
    answer = err.message === 'wireWork.request.parentMissing' ? 'Missing' : err.message;
  }
  emit('parent', flags(requested, found, temporary, parentRunAs, runAs, ai), answer);
}
function sectionsCase(asked, kind, n, earlier, held) {
  const child = {worktreeId:'w', queue: held.map((x,i) => ({state:x ? 'held' : 'pending', heldReason:String(i)}))};
  const make = (reply, n) => ({reply, changes:Array.from({length:n}, (_, i) => ({path:'p'+i}))});
  const text = resultText(child, make('done', kinds[kind] === 'done' ? n : 0), kinds[kind], 'en',
    earlier || (kinds[kind] !== 'done' && n) ? [make(earlier ? 'answer' : '', kinds[kind] === 'done' ? 0 : n)] : [], asked);
  const rows = text.split('\n');
  const hold = rows.find(l => l.startsWith('held '))?.split(' ');
  emit('sections', [...flags(asked), kind, n, Number(earlier), ...pack(held, x => Number(x))],
    [Number(rows[0] === 'asked'), hold?.[1] ?? 0, hold?.[2] ?? '-', kinds.indexOf(rows.find(l => kinds.includes(l))),
      rows.filter(l => l.startsWith('- p')).length, rows.find(l => l.startsWith('more '))?.slice(5) ?? 0,
      Number(rows.includes('earlier'))].join(','));
}
const sourceFor = (i, ai, chainCount, approval) => ({sessionId:String(i), turnId:'t', via:ai ? 'ai' : 'user', chainCount, approval});
function ownerCase(ids, ds, ts) {
  const delegations = ds.map(([id,turnId,direct,has], i) => ({
    id, turnId, origin:direct ? 'direct' : 'tool', direct:has ? {sentFrom:sourceFor(i,true,1,'full'), approval:'full'} : undefined,
  }));
  const turns = ts.map(([id, has], i) => ({id, sentFrom:has ? sourceFor(i,true,1,'full') : undefined}));
  const picked = delegationOwners({delegations,turns},ids);
  emit('owners', [...pack(ids,opt), ...pack(ds, ([id,t,d,h]) => [opt(id),opt(t),...flags(d,h)]),
    ...pack(ts, ([id,h]) => [opt(id),Number(h)])],
    [picked.owners.map(t => turns.indexOf(t)).join(','), picked.directs.map(d => d.sentFrom.sessionId).join(','),
      Number(picked.unknown)].join(';'));
}
const sessionId = 'parent-a';
const kindCode = sender => sender.via === 'ai' ? 0 : sender.via === 'local' ? 1 : 2;
const approvalCode = approval => approval === undefined ? '-' : approvalNames.indexOf(approval);
const queueState = value => value === undefined ? 0 : value ? 2 : 1;
function queueFields({state, heldReason, heldReasonI18n, chainHeld, ...payload}) {
  return [opt(JSON.stringify(payload)), opt(state), opt(heldReason), opt(heldReasonI18n), queueState(chainHeld)];
}
function deliveryCase(results, ids, ownersCase, given, human, resumer, held, limit, consent, restart, opts = {}) {
  const session = { id: sessionId, childResults:[], turns:[], delegations:[] };
  const children = new Map();
  for (const [i, [id, open, chainCount, approval, relation = 'missing-child']] of results.entries()) {
    const ownerId = `owner-${i}`;
    const childSessionId = String(i), childTurnId = `child-${i}`;
    const sentFrom = {
      via: relation === 'non-ai-child' ? 'local' : 'ai',
      sessionId: relation === 'wrong-session' ? 'elsewhere' : session.id,
      turnId: relation === 'wrong-chain' ? `other-${i}` : ownerId,
    };
    const owner = { id: sentFrom.turnId };
    if (relation === 'ai-owner') owner.sentFrom = { via:'ai' };
    if (relation === 'scheduled-local' || relation === 'ordinary-local') {
      owner.sentFrom = { via:'local', scheduled:relation === 'scheduled-local' };
    }
    if (relation === 'other-owner') owner.sentFrom = { via:'user' };
    if (relation !== 'missing-owner') session.turns.push(owner);
    if (relation !== 'missing-child') {
      const turn = { id: relation === 'missing-child-turn' ? 'different-turn' : childTurnId,
        sentFrom: relation === 'missing-child-sender' ? undefined : sentFrom };
      children.set(childSessionId, { turns:[turn] });
    }
    session.childResults.push({ id, open, chain:{chainCount,chainId:ownerId,root:`root-${i}`},
      approval:approvalNames[approval], childSessionId, childTurnId, childTitle:`title-${i}` });
  }
  const sessionOf = id => children.get(id);
  const resultFields = batch => [opt(session.id), ...pack(batch,opt), ...pack(session.childResults, (row,i) => {
    const child = sessionOf(row.childSessionId)?.turns.find(turn => turn.id === row.childTurnId)?.sentFrom;
    const owner = child && session.turns.find(turn => turn.id === child.turnId);
    return [opt(row.id), Number(row.open), i, row.chain.chainCount, approvalCode(row.approval), opt(row.chain.chainId),
      Number(!!child), ...(child ? [kindCode(child), opt(child.sessionId), opt(child.turnId)] : []),
      Number(!!owner), ...(owner ? [Number(!!owner.sentFrom),
        ...(owner.sentFrom ? [kindCode(owner.sentFrom), Number(!!owner.sentFrom.scheduled)] : [])] : [])];
  })];
  const queued = [{id:'d', delivery:[...ids], sentFrom:resumer, chainHeld:held, state:'pending'}];
  if (human || opts.humanItem) queued.push({id:'h', sentFrom:human, continuation:restart !== undefined, state:'waiting'});
  if (restart) session.turns.push({id:'r', restartAsk:{id:'h'}, sentFrom:restart.source, execution:{approval:restart.approval}});
  if (ownersCase) {
    queued[0].delivery.push('tool1','tool2','direct1');
    session.turns.push({id:'t', sentFrom:sourceFor(103,true,2,'workspace'),
      execution:ownersCase === 3 ? undefined : {approval:'ask'}});
    session.delegations.push({id:'tool1', turnId:'t'},
      {id:'tool2', turnId:ownersCase === 2 ? 'missing' : 't'},
      {id:'direct1',origin:'direct',direct:{sentFrom:sourceFor(104,true,5,'workspace'),approval:'workspace'}});
  }
  const batch = queued.flatMap(item => item.delivery ?? []);
  const fields = resultFields(batch);
  const expected = deliveryOrigin(session, batch, sessionOf);
  emit('delivery_origin', fields, expected ?
    [expected.sentFrom.sessionId, approvalLabel(expected.approval), expected.sentFrom.chainCount].join(',') : '-,Full,0',
    '', opts.label);
  const {owners, directs, unknown} = given || human || opts.humanItem ?
    {owners:[], directs:[], unknown:false} : delegationOwners(session,batch);
  const sessionApproval = opts.sessionApproval ?? restart?.sessionApproval ?? 'full';
  const scriptedApproval = sender => sender?.approval ?? sessionApproval;
  const calls = [];
  const deps = { session:sessionOf, approvalFor: (target, sender) => {
    if (target !== session) throw Error('approvalFor target session mismatch');
    calls.push(sender);
    return scriptedApproval(sender);
  }, chainLimitOf: () => limit, consented: () => consent };
  session.queue = [
    {id:'unrelated', state:'held', heldReason:'previous', heldReasonI18n:'existing-key', chainHeld:false, payload:'upstream'},
    ...queued.map(row => ({...row, payload:'queued-' + row.id})),
    {id:'d', state:'waiting', payload:'duplicate queue key'},
    {id:'tail', state:'pending', delivery:['other'], payload:'tail text'},
  ];
  const ans = deliveryStart(session, queued, given, deps, opts.recorded);
  const sources = owners.flatMap(turn => turn.execution?.approval ? [[turn.sentFrom, turn.execution.approval]] :
    turn.sentFrom ? [[turn.sentFrom, scriptedApproval(turn.sentFrom)]] : [])
    .concat(directs.map(d => [d.sentFrom,d.approval]), resumer ? [[resumer,resumer.approval]] : []);
  const same = !!(restart && human?.via === 'ai' && (!given || given === human) && restart.source?.via === 'ai'
    && restart.source.sessionId === human.sessionId && restart.source.turnId === human.turnId);
  const recovery = (given?.via === 'ai' && opts.recorded !== undefined) || (same && restart.approval !== undefined);
  const expectedCalls = owners.filter(t => !t.execution?.approval && t.sentFrom).map(t => t.sentFrom);
  if (resumer) expectedCalls.push(resumer);
  expectedCalls.push(recovery ? undefined : given ?? human);
  strictEqual(calls.length, expectedCalls.length, `approvalFor call count: ${opts.label ?? 'delivery'}`);
  for (const [i, sender] of expectedCalls.entries()) {
    strictEqual(calls[i], sender, `approvalFor argument ${i}: ${opts.label ?? 'delivery'}`);
  }
  const expectedOutput = ans.hold ? 'hold:' + ans.hold.map(row => queueFields(row).join(',')).join(';') :
    [ans.origin?.sessionId ?? '-', approvalLabel(ans.approval)].join(',');
  emit('delivery_start', [given?.sessionId ?? '-', human?.sessionId ?? '-', Number(unknown),
    approvalCode(scriptedApproval(given ?? human)), approvalCode(sessionApproval), Number(given?.via === 'ai'),
    approvalCode(opts.recorded), same ? approvalCode(restart.approval) : '-', Number(held), limit, Number(consent), ...fields,
    ...pack(sources, ([source,a]) => [Number(!!source),source?.sessionId ?? 0,Number(source?.via === 'ai'),
      source?.chainCount ?? 0,approvalCode(a)]),
    ...pack(queued,row => [opt(row.id)]), ...pack(session.queue,row => [opt(row.id), ...queueFields(row)])],
    expectedOutput + '|' + (calls.at(-1)?.sessionId ?? '-'), '', opts.label);
}

const chain = [
  {dir:'/w1', sourceRoot:'/w2', prepRoot:'/w3'},
  {dir:'/w3', sourceRoot:'/w4'},
  {dir:'/w4', sourceRoot:'/w5'},
  {dir:'/w5', sourceRoot:'/w6'},
  {dir:'/w6', sourceRoot:'/source'},
];
const projects = [{id:'parent', path:'/repo'}, {id:'nested', path:'/repo/nested'}, {id:'unrelated', path:'/other'}];
const parent = {projectId:'parent', projectPath:'/repo', folderId:'known'};
const stack = [{dir:'/wt', sourceRoot:'/repo', projectId:'parent'}, {dir:'/wt/nested', sourceRoot:'/repo/nested'}];
if (mode === 'perf') {
  earlierCase(Array.from({length:2000}, (_, i) => ['t'+i, 1, i % 4 === 0, '2026-12-08']), null, '2026-12-07');
  changedCase(0, true, Array.from({length:1000}, (_, i) => '/p/'+i), Array.from({length:1000}, (_, i) => '/p/'+i));
  originCase('/w1/src', [...Array.from({length:59}, (_, i) => ({dir:'/unused/'+i, sourceRoot:'/src'})), ...chain]);
  placeCase({parentSessionId:'p'}, parent, '/wt/nested/src', stack,
    [...Array.from({length:197}, (_, i) => ({id:'p'+i,path:'/other/'+i})), ...projects], ['known'], null);
  roomsCase(22000, 16000, 24000);
  clipCase('ê😀abcdefghij', 8, '…');
} else {
  const ts = [['older',1,false,'2026-12-06'], ['a',1,false,'2026-12-08'], ['mute',1,true,'2026-12-08'],
    ['b',1,false,'2026-12-09'], ['failed',2,false,'2026-12-08'], ['a',1,false,null], ['last',1,false,'2026-12-09']];
  for (const id of [null,'a','unknown']) for (const at of [null,'','2026-12-06','2026-12-08']) earlierCase(ts,id,at);
  earlierCase([],null,null); earlierCase(ts.slice(0,1),null,null);
  for (const h of [0,1,3,20,24000]) for (const t of [0,1,4,20,24000]) roomsCase(h,t,9);
  for (const part of ['', 'ASCII text', '가나다라마', '😀가😀abc', 'a😀b']) {
    for (let room = 0; room < 12; room++) clipCase(part, room, '…');
  }
  for (let kind = 0; kind < 4; kind++) for (const wt of [false,true]) changedCase(kind,wt,['a','b','b'],['b','c','a']);
  dropCase(['a','a','b','c'], [['a',false,false], ['b',true,false], ['c',false,true], ['d',false,false]]);
  holdCase(['a','a'], [['a',[]], ['b',['a']]]);
  for (const path of ['/w1/x','/w1','/w11','/wt/nested/x','/wt/nested','/wt/a','/','/가','/가/나']) {
    originCase(path,[...chain,...stack,{dir:'/가',sourceRoot:'/'}]);
  }
  for (const path of ['/wt','/wt/nested/a','/repo','/other','/unknown']) {
    for (const request of [{}, {isolation:{kind:'worktree'}}, {parentSessionId:'p'}, {projectId:'explicit',parentSessionId:'p'},
      {folderId:'explicit',parentSessionId:'p'}]) {
      for (const p of [parent, undefined]) placeCase(request,p,path,stack,projects,['known'],'/other/work');
    }
  }
  for (let mask=0; mask<64; mask++) parentCase(...Array.from({length:6}, (_, i) => !!(mask & (1<<i))));
  for (let kind=0; kind<4; kind++) for (const n of [0,1,49,50,51,80])
    for (const held of [[],[true],[false,true,true]]) sectionsCase(n%2===0,kind,n,n%2===1,held);
  ownerCase(['a','b','c','d'], [['a','t',false,false],['b','missing',false,false],['c','',true,true],['d','',true,false]],
    [['t',false],['t',true],['unrelated',true]]);
  ownerCase(['a','b'], [['a','t',false,false],['b','',true,true]], [['t',false],['t',true]]);
  ownerCase([],[],[]);
  for (let mask=0; mask<128; mask++) {
    const mark = i => !!(mask & (1<<i));
    deliveryCase([['x',mark(0),8,1],['y',true,8,2],['z',true,1,0]],
      mark(1) ? ['y','x','x','z','missing'] : ['x','y','x','z'], mask % 3,
      mark(2) ? sourceFor(100,true,10,'full') : undefined,
      mark(3) ? sourceFor(101,false,0,'full') : undefined,
      mark(4) ? sourceFor(102,true,8,'ask') : undefined, mark(5), 7, mark(6));
  }
  deliveryCase([],[],1,undefined,undefined,undefined,false,0,false);
  deliveryCase([],[],2,undefined,undefined,undefined,false,0,false);
  deliveryCase([['z',false,1,0]],['z'],0,undefined,undefined,undefined,false,0,false);
  const human = sourceFor(105,true,5,'full');
  for (const prior of [human, sourceFor(106,true,2,'ask'), sourceFor(105,false,0,'ask')])
    for (const given of [undefined,human,{...human}])
      deliveryCase([],[],0,given,human,undefined,false,0,false,{source:prior,approval:'ask',sessionApproval:'workspace'});
  const relations = ['missing-child', 'missing-child-turn', 'missing-child-sender', 'non-ai-child', 'wrong-session',
    'wrong-chain', 'missing-owner', 'no-owner-sender', 'ai-owner', 'scheduled-local', 'ordinary-local', 'other-owner'];
  for (const relation of relations) {
    const rows = [['x',true,8,0,relation], ['y',true,8,1,'missing-owner'], ['closed',false,99,0,'missing-child']];
    const ids = ['x','y','x','closed','missing'];
    deliveryCase(rows, ids, 0, undefined, undefined, undefined, false, 7, false, undefined, {label:relation});
    deliveryCase(rows, ids, 0, undefined, undefined, undefined, true, 7, false, undefined, {label:relation+'-chain-held'});
  }
  const recovered = sourceFor(120,true,5,'ask');
  deliveryCase([], [], 0, recovered, recovered, undefined, false, 0, false,
    {source:recovered, approval:'ask'}, {recorded:'full', sessionApproval:'workspace', label:'given-recorded-precedence'});
  deliveryCase([], [], 0, recovered, recovered, undefined, false, 0, false,
    {source:recovered, approval:'full'}, {recorded:'full', sessionApproval:'ask', label:'recorded-session-cap'});
  deliveryCase([], [], 0, recovered, recovered, undefined, false, 0, false,
    {source:recovered, approval:'workspace'}, {label:'absent-given-recorded'});
  deliveryCase([], [], 0, sourceFor(121,false,0,'ask'), undefined, undefined, false, 0, false,
    undefined, {recorded:'full', label:'non-ai-given-recorded'});
  deliveryCase([], [], 0, undefined, undefined, undefined, false, 0, false,
    undefined, {recorded:'ask', humanItem:true, label:'missing-sender-recorded'});
  deliveryCase([], [], 0, recovered, recovered, sourceFor(122,true,2,'ask'), false, 0, false,
    {source:recovered, approval:'ask'}, {recorded:'full', label:'recovery-resumer-narrows'});
  deliveryCase([], [], 3, undefined, undefined, sourceFor(122,true,2,'ask'), false, 0, false,
    undefined, {label:'legacy-owner-and-resumer-lookups'});
  deliveryCase([['open',true,15,0,'ordinary-local']], ['open'], 0, undefined, undefined, undefined, false, 0, false,
    undefined, {label:'all-exempt-remains-full'});
  appendCase(undefined,3); appendCase([],0); appendCase([3,1,2],4);
  let state = seed >>> 0;
  const pick = max => { state = (Math.imul(state, 1664525) + 1013904223) >>> 0; return (state >>> 8) % max; };
  const many = f => Array.from({length:pick(12)}, f);
  seeded = true;
  for (let i = 0; i < count; i++) {
    const key = () => ['a','b','c','가','😀',''][pick(6)];
    const stamp = () => [null,'','2026-12-07','2026-12-08'][pick(4)];
    earlierCase(many(() => [key(),pick(4),pick(5) === 0,stamp()]), pick(2) ? key() : null, stamp());
    roomsCase(pick(24050),pick(24050),pick(24000)+2);
    clipCase(many(key).join(''),pick(15),many(key).join(''));
    changedCase(pick(4),pick(2)>0,many(key),many(key));
    appendCase(many(() => pick(10)),pick(10));
    dropCase(many(key),many(() => [key(),pick(3)===0,pick(3)===0]));
    holdCase(many(key),many(() => [key(),many(key)]));
    const path = join(['/wt/nested','/wt','/w1','/repo','/other','/'][pick(6)], key()+'z');
    originCase(path,[...chain,...stack]);
    placeCase(pick(2) ? {parentSessionId:'p'} : {isolation:{kind:'worktree'}},
      pick(2) ? parent : undefined,path,stack,projects,pick(2) ? ['known'] : [],pick(2) ? null : '/repo/work');
    const resultRows = many((_, j) => ['r' + j, pick(5) !== 0, pick(6), pick(3), relations[pick(relations.length)]]);
    const batch = many(() => 'r' + pick(resultRows.length + 2));
    const sender = pick(3) ? sourceFor(130,pick(3) !== 0,4,approvalNames[pick(3)]) : undefined;
    const given = pick(3) ? (pick(2) ? sender : {...sender}) : undefined;
    const actualGiven = given?.sessionId === undefined ? undefined : given;
    const restart = sender && pick(3) !== 0 ? {source:pick(3) ? sender : undefined, approval:approvalNames[pick(3)]} : undefined;
    deliveryCase(resultRows, batch, pick(4), actualGiven, sender,
      pick(3) === 0 ? sourceFor(131,true,pick(8),approvalNames[pick(3)]) : undefined,
      pick(4) === 0, pick(6), pick(4) === 0, restart, {
        recorded: [undefined, ...approvalNames][pick(4)], sessionApproval:approvalNames[pick(3)],
        humanItem:pick(4) === 0,
      });
  }
}
process.stdout.write(JSON.stringify(cases));
