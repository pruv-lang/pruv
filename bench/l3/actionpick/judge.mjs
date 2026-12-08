import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

// Runs the exact Lair lines (src/backend/app-actions.ts, assembled and sha256-checked by run.py) with host stubs
// (REVERSIBLE_PAIR, screenGrade, appActionEffect, defaultAppActionBase, CARDLESS_ACTIONS, remoteComputerOf, host.session) and
// prints one answer line per case. A case with `kd: true` is answered by the known-difference (KD) spec: the same lines with
// `clip` cutting at a whole character (JS keeps a lone surrogate when the cut splits an astral pair), and for nearActionNames
// every non-ASCII code point mapped to a caseless private-use code point of the same UTF-16 length (JS toLowerCase is full
// Unicode, the port folds ASCII only). `--count` reports how many cases JS and the spec disagree.
const [source, data, mode] = process.argv.slice(2);
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';
const opt = value => value === undefined || value === null ? '~' : hex(value);

let pair = false;
let grade;
let table = 'read';
let cardless = false;
let remote = false;
let approvals = [];
globalThis.REVERSIBLE_PAIR = { has: () => pair };
globalThis.screenGrade = () => grade;
globalThis.defaultAppActionBase = () => 'read';
globalThis.appActionEffect = () => ({ effect: table });
globalThis.CARDLESS_ACTIONS = { has: () => cardless };
globalThis.remoteComputerOf = () => remote ? 'pc' : undefined;

const javascript = stripTypeScriptTypes(readFileSync(source, 'utf8'), { mode: 'strip' });
// The stripped clip line: find it by prefix and swap its whole line for the KD spec.
const specJavascript = javascript.split('\n').map(line => line.startsWith('const clip = ')
  ? 'const clip = (value, max) => { if (value.length <= max) return value; const cap = Math.max(0, max - 1); let out = ""; let units = 0; for (const ch of value) { if (units + ch.length > cap) break; out += ch; units += ch.length; } return out + "…"; };'
  : line).join('\n');
if (specJavascript === javascript) throw new Error('KD swap of the clip line did not match');
const load = async code => import('data:text/javascript;base64,' + Buffer.from(code).toString('base64'));
const api = await load(javascript);
const specApi = await load(specJavascript);

const OUTCOMES = ['done', 'accepted', 'blocked', 'conflict', 'partial', 'failed', 'unknown'];
const GRADES = [undefined, 'view', 'setting', 'read', 'change', 'closed'];
const EFFECTS = ['read', 'low', 'change', 'closed'];
const MODES = ['ask', 'workspace', 'full'];

// KD spec for nearActionNames: map each distinct non-ASCII code point to a private-use code point of the same UTF-16 length.
function mapper() {
  const forward = new Map();
  const back = new Map();
  const to = ch => {
    if (ch.codePointAt(0) < 128) return ch;
    if (!forward.has(ch)) {
      const base = ch.length === 2 ? 0xF0000 : 0xE000;
      const mapped = String.fromCodePoint(base + forward.size);
      forward.set(ch, mapped);
      back.set(mapped, ch);
    }
    return forward.get(ch);
  };
  return { map: text => [...text].map(to).join(''), unmap: text => [...text].map(ch => back.get(ch) ?? ch).join('') };
}

function dupArgs(c) {
  const args = {};
  const put = (target, name, value) => { if (value !== null) target[name] = value; else if (c.junk) target[name] = 5; };
  put(args, 'text', c.text); put(args, 'itemId', c.itemId); put(args, 'turnId', c.turnId);
  put(args, 'planTurnId', c.planTurnId); put(args, 'atTurnId', c.atTurnId);
  if (c.inputKind === 'array') args.input = [];
  else if (c.inputKind === 'null') args.input = null;
  else if (c.inputKind === 'string') args.input = 'x';
  else if (c.inputKind === 'record') {
    const input = {};
    put(input, 'text', c.inputText);
    if (c.sendKind === 'array') input.send = [];
    else if (c.sendKind === 'string') input.send = 'x';
    else if (c.sendKind === 'record') { const send = {}; put(send, 'text', c.sendText); put(send, 'extra', c.sendExtra); input.send = send; }
    args.input = input;
  }
  return args;
}

function resultOf(c) {
  if (c.recordKind === 'null') return null;
  if (c.recordKind === 'array') return [];
  if (c.recordKind === 'string') return 'x';
  const result = {};
  const put = (name, value) => { if (value !== null) result[name] = value; else if (c.junk) result[name] = 5; };
  put('message', c.message); put('error', c.error); put('reason', c.reason);
  if (c.conflictsKind === 'list') result.conflicts = Array.from({ length: c.conflicts }, () => 'f');
  else if (c.conflictsKind === 'empty') result.conflicts = [];
  else if (c.conflictsKind === 'object') result.conflicts = { length: 3 };
  return result;
}

function run(c, spec) {
  const a = spec ? specApi : api;
  switch (c.op) {
    case 'N': {
      const catalog = c.catalog.map(name => ({ name, kind: 'k' }));
      if (spec) {
        const m = mapper();
        const raw = m.map(c.raw);
        const mapped = c.catalog.map(name => ({ name: m.map(name), kind: 'k' }));
        const found = api.nearActionNames(mapped, raw, c.max).map(m.unmap);
        return found.length ? found.map(hex).join(',') : '-';
      }
      const found = a.nearActionNames(catalog, c.raw, c.max);
      return found.length ? found.map(hex).join(',') : '-';
    }
    case 'I': pair = c.pair; return String(a.isIrreversible({ name: c.name, kind: c.kind }));
    case 'C': return hex(a.clip(c.value, c.max));
    case 'B': return hex(a.clipBytes(c.text, c.bytes));
    case 'D': return opt(a.dupMaterial(c.name, dupArgs(c)));
    case 'O': {
      const result = resultOf(c);
      const line = a.outcomeLine(OUTCOMES[c.outcome], result, c.lang);
      return `${hex(line)}|${opt(a.outcomeDetail(result, c.lang))}`;
    }
    case 'L': return hex(a.outcomeLabel(OUTCOMES[c.outcome], c.lang));
    case 'E': {
      grade = GRADES[c.grade]; table = EFFECTS[c.table];
      return new a.Oracle().effectOf({ name: 'x' }, 'ko');
    }
    case 'K': {
      grade = GRADES[c.grade]; cardless = c.cardless; remote = c.remote;
      const name = c.scenario === 'approve' ? 'request.approve-plan' : c.scenario === 'plain' ? 'x.y' : 'request.respond-approval';
      const args = { sessionId: c.scenario === 'nosession' ? 5 : 's', turnId: 't', approvalId: 'a', attemptId: 'z' };
      approvals = c.scenario === 'question' ? [{ id: 'a', attemptId: 'z', kind: 'question' }]
        : c.scenario === 'elicitation' ? [{ id: 'a', attemptId: 'z', kind: 'elicitation' }]
        : c.scenario === 'tool' ? [{ id: 'a', attemptId: 'z', kind: 'tool' }]
        : c.scenario === 'other' ? [{ id: 'b', attemptId: 'z', kind: 'question' }] : [];
      const oracle = new a.Oracle();
      oracle.host = { session: () => c.scenario === 'nosession_turn' ? undefined : { turns: [{ id: 't', approvals }] } };
      return String(oracle.needsApprovalCard({ entry: { name }, args, effect: EFFECTS[c.effect] }, MODES[c.mode], c.auto));
    }
    default: throw new Error('op ' + c.op);
  }
}

const cases = JSON.parse(readFileSync(data, 'utf8'));
const lines = [];
let differ = 0;
for (const c of cases) {
  const answer = run(c, c.kd === true);
  if (c.kd === true && run(c, false) !== answer) differ += 1;
  lines.push(answer);
}
console.log(lines.join('\n'));
if (mode === '--count') console.error(`kd-differ ${differ}`);
