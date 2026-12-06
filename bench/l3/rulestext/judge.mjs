import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync, writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {join} from 'node:path';

// Judge for bench/l3/rulestext. The Lair code (src/backend/delegation/rules-text.ts lines 14-151 at commit 33d3e35c: delegateOffered,
// requestRulesBlock, READ_MODE_TEXT, readModeDelegationRefusal, targetLabel, delegationRulesBlock; src/shared/role-policy.ts lines
// 119-126: roleDefaultMode) is asserted by SHA-256 and executed against fakes (token text tables, fake ability lines, fake capability
// sets), so electron / node imports of the files are never loaded. Every expected value is read back from the real output
// (lines, counts, merged worker groups, engine mode lines). Writes <outdir>/rulestext.txt.
const [source, outdir, seed, randomCount] = process.argv.slice(2);
const rulesFile = readFileSync(join(source, 'src/backend/delegation/rules-text.ts'), 'utf8').split('\n');
const policyFile = readFileSync(join(source, 'src/shared/role-policy.ts'), 'utf8').split('\n');
const sha = (lines) => createHash('sha256').update(lines.join('\n') + '\n').digest('hex');
const rulesCode = rulesFile.slice(13, 151);
const modeCode = policyFile.slice(118, 126);
assert.equal(sha(rulesCode), '2167610213e2127d4945d8bf8e89719c78a76f7c00fcc38a542dcfc8711614d3');
assert.equal(sha(modeCode), 'ec03801a65d07fd27dd4ef3a8b99d642e50cddf0d63128a6dbc49383298f2e41');

// ---------------- fakes (mutated in place per case)
const REAL_ROLES = ['research', 'design', 'implement', 'verify', 'review', 'chores', 'debate', 'docs', 'translate'];
const ENGINES = ['codex', 'claude', 'agy', 'grok', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor'];
const ACP = ['opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor'];
const ROLE_IDS = [...REAL_ROLES];
const ENGINE_IDS = [...ENGINES];
const ENGINE_LABELS = Object.fromEntries(ENGINES.map(e => ['' + e, 'L_' + e]));
const state = {capTable: {}, modeOf: {}};
const realMode = new Function(stripTypeScriptTypes(modeCode.join('\n')).replace('export function', 'function') + '\nreturn roleDefaultMode;')();
const NAMES = {};
const text = {
  head: 'HEAD', frequency: {low: 'FREQ low', normal: 'FREQ normal', high: 'FREQ high'}, contractHow: 'CONTRACT',
  receiveHow: t => `RECEIVE ${t}`, followupHow: (n, t) => `FOLLOWUP ${n} ${t}`, delegateRoles: 'DELEGATE', none: 'NONE', mainRoles: 'MAIN',
  offRoles: 'OFF', reviewRounds: 'REVIEW', reviewRoundsMeaning: n => `rm${n}`, writeDelegation: 'WRITE', allow: 'allow', deny: 'deny',
  mainApplies: t => `APPLIES ${t}`, userRules: 'USER', lairDevRules: 'LAIRDEV', devRules: 'DEVRULES', targetsLimited: 'LIMITED',
  workers: 'WORKERS', engineModes: 'ENGMODES', names: NAMES, more: n => ` (+${n})`, auto: label => `auto[${label}]`,
  roleTarget: (role, name, shown) => `${role}=${shown}`,
};
const MODE_NAMES = {research: 'mr', generate: 'mg', write: 'mw', check: 'mc'};
const env = {
  ENGINE_IDS, ENGINE_LABELS, ROLE_IDS, FOLLOWUP_LIMIT: 2, DEV_RULES_MARKER: 'dev-rules',
  isAcpEngine: id => ACP.includes(id),
  engineText: (table) => table.en ?? table,
  DELEGATION_TEXT: {rules: text, ability: {modeNames: MODE_NAMES}},
  appToolName: (engine, name) => `${engine}/${name}`,
  roleDefaultMode: role => state.modeOf[role] ?? realMode(role),
  effectiveCapabilities: (engine, mode) => ({c: state.capTable[engine + '/' + mode] ?? 0}),
  abilityLine: (entry) => `AB(${entry.label}|${entry.modes.join(',')}|${JSON.stringify(entry.caps)})`,
};
const names = Object.keys(env).join(', ');
const lair = new Function('env', `const {${names}} = env;\n` + stripTypeScriptTypes(rulesCode.join('\n')).replaceAll('export function', 'function') +
  '\nreturn {delegateOffered, requestRulesBlock, readModeDelegationRefusal, targetLabel};')(env);

// ---------------- helpers
let s = Number(seed) >>> 0;
const rnd = () => { s = (s + 0x6D2B79F5) >>> 0; let t = s; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
const ri = n => Math.floor(rnd() * n);
const pick = xs => xs[ri(xs.length)];
const chance = p => rnd() < p;
const rows = [];
const counts = {};
const list = xs => (xs.length ? xs.join(',') : '-');
const flag = b => (b ? 1 : 0);
function row(tag, ...fields) { counts[tag] = (counts[tag] ?? 0) + 1; rows.push([tag, ...fields].join(' ')); }
const klass = e => (e === 'claude' ? 0 : e === 'grok' ? 1 : e === 'codex' ? 2 : ACP.includes(e) ? 3 : 4);
const MODE_BIT = {research: 1, generate: 2, write: 4, check: 8};
const MODE_CODE = {research: 0, generate: 1, write: 2, check: 3};
const MODES = ['research', 'generate', 'write', 'check'];
const USE_CODE = {delegate: 0, main: 1, off: 2};

// ---------------- cases for the small entries
const engineValues = [...ENGINES, 'zzz'];
const modeValues = ['execute', 'research', 'plan'];
function gateCases(n) {
  for (let i = 0; i < n; i++) {
    const engine = pick(engineValues), mode = pick(modeValues), temporary = chance(0.2), part = chance(0.15), nt = chance(0.5);
    const offered = lair.delegateOffered({engine, mode, temporary, participantRun: part, newThread: nt});
    row('O', klass(engine), flag(mode === 'execute'), flag(temporary), flag(part), flag(nt), flag(offered));
    const hm = chance(0.9), he = chance(0.9), inv = chance(0.1), hd = chance(0.9);
    const policy = makePolicy(0);
    const out = lair.requestRulesBlock({appTools: hd ? [{name: 'a'}, {name: 'delegate'}] : chance(0.5) ? undefined : [{name: 'a'}], mode,
      requestEngine: he ? engine : undefined, temporary, policyInvalid: inv, newThread: nt, main: hm ? {engine: 'claude', model: 'm'} : undefined,
      resolve: () => policy, language: 'en'});
    const offeredReal = lair.delegateOffered({engine, mode, temporary, newThread: nt});
    const expected = out === undefined ? 0 : out.includes('This request is in read mode, so only research can be delegated.') ? 2 : 1;
    row('G', flag(hm), flag(he), flag(inv), flag(hd), flag(offeredReal), flag(engine === 'codex'), flag(mode === 'execute'), expected);
    const dm = pick(['research', 'generate', 'write', 'check']);
    const reqMode = pick(['execute', 'research', 'plan', undefined]);
    const refusal = lair.readModeDelegationRefusal({engine: chance(0.9) ? engine : undefined, requestMode: reqMode, delegateMode: dm, language: 'en'});
    // the same engine value drives both the call and the flag
    const eng2 = pick([...engineValues, undefined]);
    const r2 = lair.readModeDelegationRefusal({engine: eng2, requestMode: reqMode, delegateMode: dm, language: 'en'});
    row('R', flag(eng2 === 'codex'), reqMode === 'research' ? 1 : reqMode === 'plan' ? 2 : 0, flag(dm === 'research'), flag(r2 !== undefined));
    void refusal;
  }
}
function labelCases(n) {
  for (let i = 0; i < n; i++) {
    const engine = chance(0.85) ? pick(ENGINES) : 'zzz', model = pick(['', 'mod1', 'mod2']), effort = pick([undefined, '', 'eff1']), speed = pick([undefined, '', 'sp1']);
    const out = lair.targetLabel(engine, model, effort, speed);
    const [base, tail] = out.split(' · ');
    const toks = base.split(' ').filter(Boolean);
    const mask = flag(toks.some(t => t.startsWith('L_'))) + 2 * flag(toks.some(t => t.startsWith('mod'))) + 4 * flag(toks.some(t => t.startsWith('eff'))) + 8 * flag(tail !== undefined);
    // the join rule: non-empty parts separated by one space, then " · speed" when speed is non-empty
    assert.equal(out, toks.join(' ') + (tail !== undefined ? ' · ' + tail : ''));
    row('L', flag(engine !== 'zzz'), flag(model !== ''), flag(!!effort), flag(!!speed), mask);
  }
}

// ---------------- policy cases (the whole block, read back)
function makePolicy(k) {
  const roles = {};
  for (const role of ROLE_IDS) {
    const use = pick(['delegate', 'delegate', 'main', 'off']);
    const nt = pick([0, 0, 1, 1, 2, 3]);
    const targets = [];
    for (let t = 0; t < nt; t++) {
      targets.push({target: {engine: pick(ENGINES), model: pick(['', 'mod1', 'mod2', 'mod3']), ...(chance(0.5) ? {effort: pick(['', 'eff1', 'eff2'])} : {}), ...(chance(0.4) ? {speed: pick(['', 'sp1'])} : {})}});
    }
    roles[role] = {use, targets};
  }
  const allowedTargets = chance(0.5) ? 'all' : ENGINES.filter(() => chance(0.6)).map(engine => ({engine}));
  const notes = pick(['', '', 'lair-dev', 'dev-rules', 'my rules', 'x']);
  return {roles, rules: {frequency: pick(['low', 'normal', 'high']), reviewRounds: ri(4), allowWrite: chance(0.6), mainApplies: chance(0.5), allowedTargets, notes, delegationAccounts: {}}};
}
function setRoles(k) {
  ROLE_IDS.length = 0;
  for (const key of Object.keys(NAMES)) delete NAMES[key];
  state.modeOf = {};
  if (k === 0) ROLE_IDS.push(...REAL_ROLES);
  else for (let i = 0; i < k; i++) { ROLE_IDS.push('r' + i); state.modeOf['r' + i] = pick(MODES); }
  for (const role of ROLE_IDS) NAMES[role] = 'N_' + role;
  NAMES.verify ??= 'N_verify';
  state.capTable = {};
  for (const e of ENGINES) for (const m of MODES) state.capTable[e + '/' + m] = ri(3);
}
const FIXED = {line: 'This request is in read mode, so only research can be delegated.', high: 'How to decide'};
function parse(out) {
  const lines = out.split('\n');
  const plan = [];
  const info = {delegated: [], workers: [], engines: [], main: [], off: []};
  for (let i = 0; i < lines.length; i++) {
    const l = lines[i];
    const sub = () => { const a = []; while (i + 1 < lines.length && lines[i + 1].startsWith('- ')) a.push(lines[++i]); return a; };
    if (l === 'HEAD') plan.push(1, 0);
    else if (l.startsWith('FREQ ')) plan.push(2, 0);
    else if (l.startsWith(FIXED.high)) plan.push(3, 0);
    else if (l === 'CONTRACT') plan.push(4, 0);
    else if (l.startsWith('RECEIVE ')) plan.push(5, 0);
    else if (l.startsWith('FOLLOWUP ')) plan.push(6, 0);
    else if (l === 'DELEGATE: NONE') plan.push(8, 0);
    else if (l === 'DELEGATE:') { const a = sub(); info.delegated = a; plan.push(7, a.length); }
    else if (l.startsWith('MAIN: ') || l.startsWith('OFF: ')) {
      const main = l.startsWith('MAIN: ');
      const rest = l.slice(l.indexOf(': ') + 2);
      const roles = rest === 'NONE' ? [] : rest.split(/, (?=\w+: )/).map(p => p.split(': ')[0]);
      (main ? info.main : info.off).push(...roles);
      plan.push(main ? 9 : 10, roles.length);
    }
    else if (l.startsWith('REVIEW: ')) plan.push(11, 0);
    else if (l.startsWith('WRITE: ')) plan.push(12, 0);
    else if (l === FIXED.line) plan.push(13, 0);
    else if (l.startsWith('APPLIES ')) plan.push(14, 0);
    else if (l.startsWith('USER: ')) plan.push(15, l === 'USER: LAIRDEV' ? 1 : l === 'USER: DEVRULES' ? 2 : 3);
    else if (l === 'LIMITED') plan.push(16, 0);
    else if (l === 'WORKERS:') { const a = sub(); info.workers = a; plan.push(17, a.length); }
    else if (l === 'ENGMODES:') { const a = sub(); info.engines = a; plan.push(18, a.length); }
    else throw new Error('unparsed line: ' + l);
  }
  return {plan, info};
}
const labelMask = label => {
  const [base, tail] = label.split(' · ');
  const toks = base.split(' ').filter(Boolean);
  return flag(toks.some(t => t.startsWith('L_'))) + 2 * flag(toks.some(t => t.startsWith('mod'))) + 4 * flag(toks.some(t => t.startsWith('eff'))) + 8 * flag(tail !== undefined);
};
function blockCases(n) {
  for (let c = 0; c < n; c++) {
    setRoles(chance(0.6) ? 0 : 1 + ri(24));
    const policy = makePolicy();
    const engine = pick(['claude', 'grok', 'codex', 'opencode']);
    const mode = pick(modeValues);
    const newThread = engine === 'codex' ? true : chance(0.5);
    const readOnly = engine === 'codex' && mode !== 'execute';
    const speedLabel = pick([undefined, () => undefined, () => '', () => 'lbl']);
    const hasModes = chance(0.8);
    const modeLists = Object.fromEntries(ENGINES.map(e => [e, chance(0.15) ? undefined : MODES.filter(() => chance(0.6))]));
    const main = {engine: pick(ENGINES), model: pick(['', 'mod9']), ...(chance(0.5) ? {effort: pick(['', 'eff9'])} : {})};
    const out = lair.requestRulesBlock({appTools: [{name: 'delegate'}], mode, requestEngine: engine, policyInvalid: false, newThread, main, resolve: () => policy, language: 'en',
      ...(speedLabel ? {speedLabel} : {}), ...(hasModes ? {workerModesOf: e => modeLists[e]} : {})});
    assert.ok(out !== undefined);
    const {plan, info} = parse(out);
    const nR = ROLE_IDS.length;
    // lines_plan
    const notesKind = policy.rules.notes === '' ? 0 : policy.rules.notes === 'lair-dev' ? 1 : policy.rules.notes === 'dev-rules' ? 2 : 3;
    row('P', flag(readOnly), flag(policy.rules.frequency === 'high'), info.delegated.length, info.main.length, info.off.length, flag(policy.rules.mainApplies),
      notesKind, flag(policy.rules.allowedTargets !== 'all'), info.workers.length, info.engines.length, list(plan));
    // roles_with: the roles listed under delegate / main / off, read back from the lines
    const uses = ROLE_IDS.map(r => USE_CODE[policy.roles[r].use]);
    const dr = ROLE_IDS.map(r => flag(env.roleDefaultMode(r) === 'research'));
    const listed = {0: info.delegated.map(l => l.slice(2).split('=')[0]), 1: info.main, 2: info.off};
    for (const want of [0, 1, 2]) row('W', list(uses), list(dr), want, flag(readOnly), list(ROLE_IDS.map(r => flag(listed[want].includes(r)))));
    // delegated_plan and merge_workers: the host items are the delegated roles in order
    const items = ROLE_IDS.filter(r => policy.roles[r].use === 'delegate' && (!readOnly || env.roleDefaultMode(r) === 'research'));
    assert.equal(items.length, info.delegated.length);
    const hf = [], tc = [], fm = [], fe = [], fs = [], expD = [];
    const wl = [], capIds = [], modeCodes = [];
    const capKey = new Map(), labelKey = new Map();
    const itemKeys = [];
    items.forEach((role, idx) => {
      const targets = policy.roles[role].targets;
      const first = targets[0]?.target;
      hf.push(flag(!!first)); tc.push(targets.length);
      fm.push(flag(!!first && first.model !== '')); fe.push(flag(!!first && !!first.effort));
      const speed = first && first.speed ? speedLabel?.(first) ?? first.speed : undefined;
      fs.push(flag(!!speed));
      const shownLine = info.delegated[idx].slice(2).split('=').slice(1).join('=');
      let kind = 0, more = 0, label = shownLine;
      if (label.startsWith('auto[')) { kind = 2; label = label.slice(5, -1); }
      else { const m = / \(\+(\d+)\)$/.exec(label); if (m) { kind = 1; more = Number(m[1]); label = label.slice(0, m.index); } }
      assert.equal(kind === 2, !first);
      const lm = labelMask(label);
      expD.push(kind, more, lm, lm & 3, kind === 2 ? 1 : 0);
      const eng = first ? first.engine : main.engine;
      const worker = lair.targetLabel(eng, first ? first.model : main.model);
      const mode = env.roleDefaultMode(role);
      const caps = JSON.stringify(env.effectiveCapabilities(eng, mode));
      if (!labelKey.has(worker)) labelKey.set(worker, labelKey.size);
      if (!capKey.has(caps)) capKey.set(caps, capKey.size);
      wl.push(labelKey.get(worker)); capIds.push(capKey.get(caps)); modeCodes.push(MODE_CODE[mode]);
      itemKeys.push(worker + '\n' + caps);
    });
    const mainModelOk = main.model !== '', mainEffortOk = !!main.effort;
    row('D', list(hf), list(tc), list(fm), list(fe), list(fs), flag(mainModelOk), flag(mainEffortOk), list(expD));
    // the merged groups, read back from the ability lines: AB(label|modes|caps)
    const expM = [];
    for (const l of info.workers) {
      const m = /^- AB\((.*)\|([a-z,]*)\|(\{.*\})\)$/.exec(l);
      assert.ok(m, l);
      const first = itemKeys.indexOf(m[1] + '\n' + m[3]);
      assert.ok(first >= 0);
      const modes = m[2].split(',').map(x => MODE_CODE[x]);
      expM.push(first, modes.length, ...modes);
    }
    row('M', list(wl), list(capIds), list(modeCodes), list(expM));
    // engine_mode_lines
    if (hasModes) {
      const allowed = ENGINES.map(e => flag(policy.rules.allowedTargets === 'all' || policy.rules.allowedTargets.some(m => m.engine === e)));
      const bits = ENGINES.map(e => (modeLists[e] ?? []).reduce((a, m) => a + MODE_BIT[m], 0));
      const expE = ENGINES.map(() => 0);
      for (const l of info.engines) {
        const m = /^- L_(\w+): ([a-z, ]+)$/.exec(l);
        assert.ok(m, l);
        const names = m[2].split(', ');
        expE[ENGINES.indexOf(m[1])] = names.reduce((a, nm) => a + MODE_BIT[Object.keys(MODE_NAMES).find(k => MODE_NAMES[k] === nm)], 0);
      }
      row('E', list(allowed), list(bits), flag(readOnly), flag(policy.rules.allowWrite), flag(mode === 'execute'), list(expE));
    }
    void nR;
  }
}

const total = Number(randomCount);
gateCases(Math.max(40, total));
labelCases(Math.max(40, Math.floor(total / 2)));
blockCases(Math.max(40, total));
writeFileSync(join(outdir, 'rulestext.txt'), rows.join('\n') + '\n');
console.log(`oracle: ${rows.length} cases ${Object.entries(counts).map(([k, v]) => k + '=' + v).join(' ')}`);
