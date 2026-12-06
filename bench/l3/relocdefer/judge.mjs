import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const sourcePath = 'src/backend/project-relocate/deferred.ts';
const ranges = [[32, 41], [44, 68], [74, 90]];
// SHA-256 of each audited line (without its newline), in range order.
const expected = [
  "a15e4d74b952f922ee73ff12b66446f1f6711ac257bc63d7d8d8d97e23fc2a6f",
  "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
  "48ed6a77113d53f3d1ccd232e36c05f7df8e6f87ac1a1977d7e271872e40ca9b",
  "20d229e2e29ef1c4c52222c0f3ab18502092d365c6424b87bc58faf21f6212ce",
  "1cb114d784c3ce0b0869a4cde83c69ea67dde71aa09260a760277e361f602e86",
  "a652f8a9dbab248f791aff21f7d9bf0be1c0979144d165700b938cc52621add5",
  "02ba361c7bae7f3b123d16097d37263404a1e6b0b6546a655693321c9243e7ad",
  "737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20",
  "bbbb6726f2f8bb49c3d49eb517f6723cf6b98657205eac1ac353f1dcebe36e97",
  "d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2",
  "bce81a68cd2b115c3fcdac9010aaed62405d4515cc6fdf8b82c8c819f68955e7",
  "0d686b75cf3c8ea58d591ce3a42f9d1a065a7db0594a1f9770bbbb30064a6c12",
  "bef85f575cf37559895b0a8358ba57809ef7bd98fc3b43f5d78bc7bc3444a378",
  "dfafc6a4d4b11aa08bdb53e88e6a86fafd1004c0badaaf3fba9aef2079d9c280",
  "d05d0e586ef731796e60089d756e55d2684ee1d6d064adf44e825ccc1eedf919",
  "68558a05e5c62d5eb917ed736a39296156820d03ffeca14159d2ef9f781e1a57",
  "737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20",
  "eecade8f83b97e1d0490cf78e5459472b5dbfe94b187cc63a63e7819083426f1",
  "17d1eae5e639d8d257aaa7a4d7be9c7216e4d7b908a3598dd40ecae23700d35d",
  "4a8f7ff011f3bc1d721c4e9d69045f9d47ce40e8db8b8f7ee90abad671217cfe",
  "2cdebde52086ad3d8d0e20e92a8c46716d0f5c26a8d94dc166c6e6ce04960c6f",
  "ea516012321da37332d42546d33815c13794ee595b73a9ffca76060fe0fa16b8",
  "5c43b57be559fc41aed78aac9deac7f7576a03f2e1ca948281601e7fc1d2ab7a",
  "40ad9bd1fbe28320c8bd4a321fcf2be72ff8d3b1dc14e282f3832de265745633",
  "2b1fbd3e176d769d173f22abead9f5f13e79206c1f4be1c3d082781c6159003f",
  "2467352af37285805c74a20ef1b2a753ebf2d0ed4d4d5f1eba764e5e6d216036",
  "737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20",
  "7bf776f47450477a25c064e2a07998a3b058485ff8a72ff7a23c2c03f60efa2a",
  "4e0fb0c2d6864f02de3dcd0377edd8670405e619f852ba50f9428f6c463c1091",
  "273dee8f8a1b2e49020749039151a24f7245993283171650ceb8863e6d9bf945",
  "c9c0ffe4550438abcc78715fde289f20de2895452f8dffcefe1484305c91fc5e",
  "61a6e69b50a989f08963adb768695a0341102152f37d2d499d6d13fdb5abb27e",
  "104b5ab5fb09716ef93d2fa9f919892bb70b50a624f5b98f8b5ee50159337f05",
  "b4c8651c0555230b3b92516024f842574260fa7ea4d1c0fed820550a29425ac0",
  "d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2",
  "a8038787eaf90b43e5e2d662278464a3ab3824c4687165f7fcd5abeef095c7b6",
  "f9eb0ed7a95e78827bd8a8c437803514b546efbfba7b2c65957c46228f8861fd",
  "1e054c6d5944060e778a7d90c4427a61d597994090441386a9e8fb1481b0df99",
  "3f8a40d89b959c2d1f6d516237d213a8f5c55941de09d9aedf36088f5fb5202d",
  "b6ae7f2a266f2d7e5061b0049c34418e7a24a31ae065a1ee378aa84f0f3cc31d",
  "339c57f372df0f4996ea1bd3b1f9b23f6af7388dd34c2cca40483bb96ed65be2",
  "95db6a855c69eabb88651b6e3dd48ebbc089946eecc776236eeb8ee1fdfc1836",
  "498c02b4db8476ee85036047f936a8436505109462301a4cecb4b0a7b10e569d",
  "95c6e520676770aa1e28c85eaea8e5d2957eaa916ad1f7027a3f302fc9456227",
  "5c0254acd0251619029b7742ce33ed692f1099571cf182117eb4e87b71bcf031",
  "ace3e1ec12734881e6e41e8b74a6bab6187b3a1d7c7a66f69512067f6d0dcc00",
  "bdd9a001b2ad2d30f75a861161771f09c46420fcb360646b4508998fa9607a49",
  "18482382cd0936c70faf7d6cd4f49b61ac55ec8dfcc623a2bd19853bd363702a",
  "722bc95be6ff6bf45e5017c71883eb6509353d0e8c5b6acd90d0cbb0a6b67573",
  "44c02b5c8575369cbff37243b7f5462925d769819a237b03e7d8fe24401c99f0",
  "737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20",
  "d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2"
];
const lines = readFileSync(join(process.argv[2], sourcePath), 'utf8').split('\n');
let index = 0;
const selected = ranges.flatMap(([first, last]) => {
  const piece = lines.slice(first - 1, last);
  for (let i = 0; i <= last - first; i++) {
    if (piece[i] === undefined ||
        createHash('sha256').update(piece[i]).digest('hex') !== expected[index++]) {
      throw new Error(`Lair 33d3e35c source mismatch at ${sourcePath}:${first + i}`);
    }
  }
  return piece;
});
const code = stripTypeScriptTypes(selected.join('\n').replace(/^export /gm, ''));
const instantiate = new Function('WireError', 'wire', 'wireLocal', 'wireReason', 'samePath',
  'planRenameTarget', 'validateRelocateTarget', 'relocateScope', 'checkRelocateInside',
  'relocateBlocks', 'planIdOf', code + '\nreturn { reserveProjectRelocation, afterTurnProjectRelocation };');

const prefix = 'wireWork.relocate.';
const wire = (key, args) => args === undefined ? key : { key, ...args };
class WireError extends Error {
  constructor(key, text) { super(text); this.key = key; }
}
const wireReason = error => ({ reason: error.message, reasonKey: error.key });
const wireLocal = (_i18n, fallback, locale) => `${locale}:${fallback}`;
const throwFake = name => { throw new WireError(prefix + name, name); };
const planFields = (plan, options) => [
  plan.projectId, plan.planId, plan.from, plan.to, Number(plan.oldExists), plan.counts.sessions,
  plan.sessionIds.join(','), plan.blocks.length, plan.unmanagedWorktrees.join(','),
  Number(plan.unmanagedUnknown), plan.rename?.fromName ?? '-', plan.rename?.toName ?? '-',
  Number(options?.rename === true),
].join(':');

const makeEntry = (projectId, rename = false, expectPresent = true, same = true) => ({
  turnId: 'turn', kind: rename ? 'rename' : 'relocate',
  request: {
    kind: rename ? 'rename-project' : 'relocate-project',
    ...(expectPresent ? { expectFrom: same ? '/from' : '/other' } : {}),
    name: 'new', path: '/to', trust: true, broad: false,
  },
  plan: {
    projectId, planId: 'original', from: '/preview-from', to: '/preview-to',
    oldExists: false, counts: { sessions: 1 }, sessionIds: ['preview'], blocks: ['preview'],
    unmanagedWorktrees: ['/git'], unmanagedUnknown: true,
  },
  gitTops: ['/top'],
});

async function run(line) {
  const [kind, ...words] = line.split(' ');
  const trace = [];
  const emit = value => { trace.push(value); };
  const [held, matching, proceed, found, expectPresent, same, rename,
    targetOk, insideOk, blocksCount, idEqual, commitMode] =
    kind === 'R' ? [] : words.map(Number);
  const locateTarget = (name, to) => {
    emit(name);
    if (!targetOk) throwFake('targetError');
    return to;
  };
  const api = instantiate(WireError, wire, wireLocal, wireReason,
    (a, b) => { emit(`samePath:${a}:${b}`); return a === b; },
    () => ({ to: locateTarget('planRenameTarget', '/renamed'), fromName: 'old', toName: 'new' }),
    () => locateTarget('validateRelocateTarget', '/to'),
    (_deps, project, to) => {
      emit(`relocateScope:${project.id}:${to}`);
      return { from: project.path, oldExists: true, sessionIds: ['s', 'child'], counts: { sessions: 2 } };
    },
    () => { emit('checkRelocateInside'); if (!insideOk) throwFake('insideError'); },
    (_deps, _scope, gitTops, heldKind) => {
      emit(`relocateBlocks:${gitTops.join(',')}:${heldKind}`);
      return Array(blocksCount).fill('busy');
    },
    ({ from, to, sessionIds, counts, unmanagedWorktrees, unmanagedUnknown, rename: names }) => {
      emit(['planIdOf', from, to, sessionIds.join(','), counts.sessions,
        unmanagedWorktrees.join(','), Number(unmanagedUnknown),
        names?.fromName ?? '-', names?.toName ?? '-'].join(':'));
      return idEqual ? 'original' : 'changed';
    });
  const reserve = (session, entry) => {
    try {
      api.reserveProjectRelocation(session, entry);
      emit('reserve:ok');
    } catch (error) {
      if (!(error instanceof WireError)) throw error;
      emit(`reserve:${error.key}:${error.message}`);
    }
  };
  if (kind === 'R') {
    for (const word of words) {
      const [session, project] = word.split(':');
      reserve(session, makeEntry(project));
    }
  } else if (kind === 'T' || kind === 'K') {
    const deps = {
      project: id => { emit(`project:${id}`); return found ? { id, path: '/from' } : undefined; },
      workspaceRoot: () => { emit('workspaceRoot'); return '/workspace'; },
      dataDirectory: () => { emit('dataDirectory'); return '/data'; },
      projects: () => { emit('projects'); return []; },
      commit: (plan, options) => {
        emit(`commit:${planFields(plan, options)}`);
        if (commitMode === 1) throwFake('commitError');
        if (commitMode === 2) return Promise.reject(new WireError(prefix + 'commitError', 'commitError'));
        return {};
      },
      notify: (text, { key, title, reasonKey }) => emit(`notify:${text}:${key}:${title}:${reasonKey}`),
    };
    if (held) api.reserveProjectRelocation('s', makeEntry('17', rename, expectPresent, same));
    api.afterTurnProjectRelocation(deps, { id: 's', title: 'Session' }, matching ? 'turn' : 'other', !!proceed);
    emit('returned');
    reserve('s', makeEntry('99'));
    await Promise.resolve();
  } else {
    throw new Error(`unknown fixture kind: ${kind}`);
  }
  return trace.join('|');
}

const fixtures = readFileSync(0, 'utf8').trimEnd().split('\n');
for (const fixture of fixtures) console.log(await run(fixture));
