import {readFileSync, openSync, closeSync, writeFileSync} from 'node:fs';
import {registerHooks, stripTypeScriptTypes} from 'node:module';
import {pathToFileURL} from 'node:url';
import assert from 'node:assert/strict';
import {cases} from './generator.mjs';

// Limit the dependency graph to the archived declarations used in this test.
const base = pathToFileURL(process.argv[2] + '/src/').href;
function extract(src, pattern) {
  const match = src.match(pattern);
  assert(match, String(pattern));
  return match[0];
}
registerHooks({
  resolve(name, context, next) {
    if (context.parentURL?.startsWith(base) && name.startsWith('.')) {
      return {url: new URL(name.replace(/\.js$/, '') + '.ts', context.parentURL).href, shortCircuit: true};
    }
    return next(name, context);
  },
  load(url, context, next) {
    if (!url.startsWith(base)) return next(url, context);
    let s = readFileSync(new URL(url), 'utf8');
    if (url.endsWith('/handoff.ts')) {
      s = [extract(s, /^import .* from '\.\.\/shared\/engine-text';/m),
        extract(s, /^const DELIVERY_ONLY_LINE = \{[^]*?^\} as const;/m),
        extract(s, /^export function restartLines\([^]*?^\}/m)].join('\n');
    } else if (url.endsWith('/delegation/contract.ts')) {
      s = [extract(s, /^import \{ engineText,.*$/m), extract(s, /^import \{ DELEGATION_TEXT .*$/m),
        extract(s, /^export function deliveryOnlyText\([^]*?^\}/m)].join('\n');
    } else if (url.endsWith('/shared/contracts.ts')) {
      s = s.match(/^export const (?:ACP_|RETIRED_)?ENGINE_IDS:.*$/gm).join('\n');
    }
    return {source: stripTypeScriptTypes(s), format: 'module', shortCircuit: true};
  }
});

const api = await import(base + 'backend/engine-input.ts');
const hex = s => s === undefined ? '-' : 's' + Buffer.from(s).toString('hex');
const list = (xs, encode) => [xs.length, ...xs.flatMap(encode)];
const optional = (x, encode) => x === undefined ? [0] : [1, ...encode(x)];
const input = openSync('work/inputs', 'w'), expected = openSync('work/oracle', 'w');
let count = 0;
for (const {request: req, answers: d} of cases()) {
  const {turn: t, session: s, mode, language, appTools, participantRun, reattached, resumeThreadId} = req;
  const fields = [
    mode, language, +participantRun, hex(s.parent?.sessionId), +!!s.settingsAssistant,
    ...list(s.turns, row => [hex(row.id), hex(row.plan?.text)]),
    hex(t.id), hex(t.prompt), hex(t.planOf), hex(t.reviseOf), +!!t.noParentReport,
    hex(t.handoff?.text), ...optional(t.delivery, v => [hex(v.text)]),
    ...optional(t.relocated, v => [hex(v.from), hex(v.to)]),
    ...optional(t.answerLanguage, v => [hex(v.name), hex(v.code), hex(v.changedFrom)]),
    ...optional(t.execution, v => [hex(v.engine), hex(v.outputFolder), ...list(v.folders ?? [], hex)]),
    ...list(appTools ?? [], v => hex(v.name)), ...list(reattached, v => hex(v.id)),
    ...[d.chat,d.source,d.memory,d.catalog,d.stop,d.rules].map(hex),
    +d.childActions, +d.stopActions, +d.restartLong, +d.pickMemory, +d.pickRules, +d.pickOutput
  ];
  // appActionsOn can return different answers at the two call sites.
  const actions = s.parent ? [d.childActions, d.stopActions] : [d.stopActions];
  const answer = (value, ...args) => (...actual) => {
    assert.equal(actual.length, args.length);
    args.forEach((v, i) => assert.equal(actual[i], v));
    return value;
  };
  const result = api.engineRequestText({
    chatRefContext: answer(d.chat, t, s), sourceText: answer(d.source, t.id),
    memoryText: answer(d.memory, t, s), catalogContext: answer(d.catalog, s),
    stopContext: answer(d.stop, s, t, language), appActionsOn: () => actions.shift(),
    restartLong: answer(d.restartLong, s, t), delegationRules: answer(d.rules, s, t, mode, appTools),
    pickBlocks(session, turn, resume, blocks) {
      assert.equal(session, s);
      assert.equal(turn, t);
      assert.equal(resume, resumeThreadId);
      return {memory: d.pickMemory ? blocks.memory : undefined,
              rules: d.pickRules ? blocks.rules : undefined,
              output: d.pickOutput ? blocks.output : undefined};
    }
  }, req);
  assert.equal(actions.length, participantRun ? (s.parent ? 2 : 1) : 0);
  writeFileSync(input, fields.join(' ') + '\n');
  writeFileSync(expected, [api.branchExtraHead(language), result.modeNote, result.approvedPlan,
    result.prompt, result.context, result.appToolsContext].map(hex).join(' ') + '\n');
  count++;
}
closeSync(input);
closeSync(expected);
console.log({count});
