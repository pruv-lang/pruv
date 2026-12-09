import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

// Runs the exact Lair lines (src/backend/app-actions.ts ID 243, isRecord 299, readRoot 326-337, readSentFrom 339-352,
// deliveryOnly 365-367, unattendedScreen 370-372, LEAN 384, leanResultOf 416-420, clipBytes 756-760, limited 766-777,
// limitedWithMergeNextStep 857-860, sawExternal 871-875, outcomeDetailI18n 952-955, with src/shared/core-types.ts
// REMOTE_AI_TITLE_MAX 33 and src/shared/i18n/wire.ts isWireText 39-46), sha256-checked and assembled by run.py, and
// prints, per case, the harness wire line and the answer, separated by a tab. Host stubs: `mergeGuide(language)` returns
// its argument (the case passes the guide text as the language) and `redact` is the identity. Answers:
//   S: JSON.stringify(readSentFrom(value)) (hex) or `~` for undefined;
//   L: `=` when leanResultOf returns the same value, else the spec text (hex, KD-1);
//   M: the spec text of limitedWithMergeNextStep (hex, KD-1);
//   T: sawExternal and unattendedScreen as two digits;
//   O: JSON.stringify(outcomeDetailI18n(value)) (hex) or `~`.
// The host passes JSON.stringify(value) text (KD-2: canonical tokens by construction). KD-1: the port writes the
// members of `{ ok: true, ...(sessionId), ...rest }` / `{ ...JSON.parse(text), nextStep }` in its own order (a repeated
// key is written twice, integer-like keys stay in place); every such case is answered by the spec text, and the spec
// text must equal JS after JSON.parse (which keeps the first place of a repeated key with the last value and moves
// integer-like keys first). KD-4: no lone surrogate. KD-5: `extra` has no ok / truncated / preview / integer-like key,
// and an attached merge never spreads a string or an array.
const [source, data] = process.argv.slice(2);
const hexOf = text => 's' + Buffer.from(text, 'utf8').toString('hex');

const javascript = stripTypeScriptTypes(readFileSync(source, 'utf8'), { mode: 'strip' });
const api = await import('data:text/javascript;base64,' + Buffer.from(javascript).toString('base64'));

const lone = text => /[\ud800-\udbff](?![\udc00-\udfff])|(?<![\ud800-\udbff])[\udc00-\udfff]/.test(text);
function strings(value, out = []) {
  if (typeof value === 'string') out.push(value);
  else if (value !== null && typeof value === 'object') for (const [k, v] of Object.entries(value)) { out.push(k); strings(v, out); }
  return out;
}
const integerKey = key => /^(0|[1-9][0-9]*)$/.test(key) && Number(key) < 2 ** 32 - 1;
let kd1 = 0;
// The TS unions in their declaration order (src/shared/approval.ts 107 / 193, preview-agent.ts 271, session-run.ts 141):
// the harness enums use the same order.
const KINDS = {
  approval: ['command', 'file-change', 'question', 'elicitation', 'browser-origin', 'browser-handoff', 'browser-action', 'mcp-tool', 'app-action'],
  status: ['pending', 'accepted', 'declined', 'expired'],
  noImage: ['external', 'user-tab', 'human', 'limit', 'dialog', 'closed', 'changed', 'failed'],
  activity: ['note', 'reasoning', 'plan', 'command', 'file-change', 'tool', 'web-search', 'image', 'agent', 'notice'],
};

function spec(i, js, text) {
  if (JSON.stringify(JSON.parse(text)) !== js) throw new Error(`case ${i}: JS and the spec differ beyond KD-1\n${js}\n${text}`);
  if (text !== js) kd1 += 1;
  return text;
}

function answer(i, c) {
  const text = c.value === undefined ? undefined : JSON.stringify(c.value);
  for (const part of [c.value, c.extra, c.guide, c.turn]) if (strings(part).some(lone)) throw new Error(`case ${i}: lone surrogate (KD-4)`);
  if (c.op === 'S') {
    const out = api.readSentFrom(JSON.parse(text));
    return `S ${hexOf(text)}\t${out === undefined ? '~' : hexOf(JSON.stringify(out))}`;
  }
  if (c.op === 'L') {
    const parsed = JSON.parse(text);
    const out = api.leanResultOf(parsed);
    if (out === parsed) return `L ${hexOf(text)}\t=`;
    const id = parsed.session?.id;
    let own = '{"ok":true' + (id ? ',"sessionId":' + JSON.stringify(id) : '');
    for (const [k, v] of Object.entries(parsed)) if (k !== '__leanSnapshot' && k !== 'session') own += ',' + JSON.stringify(k) + ':' + JSON.stringify(v);
    return `L ${hexOf(text)}\t${hexOf(spec(i, JSON.stringify(out), own + '}'))}`;
  }
  if (c.op === 'M') {
    const keys = Object.keys(c.extra);
    if (keys.some(k => k === 'ok' || k === 'truncated' || k === 'preview' || integerKey(k))) throw new Error(`case ${i}: extra key (KD-5)`);
    const base = api.limited(JSON.parse(text), c.bytes, c.extra);
    const shape = JSON.parse(base);
    if (c.attach && (typeof shape === 'string' || Array.isArray(shape))) throw new Error(`case ${i}: spread of a string / array (KD-5)`);
    const out = api.limitedWithMergeNextStep(JSON.parse(text), c.bytes, c.extra, c.guide, c.attach, t => t);
    const members = JSON.stringify(c.extra).slice(1, -1);
    let own = base;
    if (c.attach) own = (base.length > 2 && base[0] === '{' ? base.slice(0, -1) + ',' : '{') + '"nextStep":' + JSON.stringify(c.guide) + '}';
    return `M ${c.bytes} ${c.attach ? 1 : 0} ${hexOf(text)} ${hexOf(members)} ${hexOf(c.guide)}\t${hexOf(spec(i, out, own))}`;
  }
  if (c.op === 'T') {
    const t = c.turn;
    const wire = `T ${t.delivery ? 1 : 0} ${t.attachments?.length ?? 0} ${hexOf(t.prompt)}`
      + ` ${(t.approvals ?? []).length}` + (t.approvals ?? []).map(a => ` ${KINDS.approval.indexOf(a.kind)} ${KINDS.status.indexOf(a.status)}`).join('')
      + ` ${(t.browser?.steps ?? []).length}` + (t.browser?.steps ?? []).map(s => ` ${s.noImage === undefined ? '~' : KINDS.noImage.indexOf(s.noImage)}`).join('')
      + ` ${(t.activity ?? []).length}` + (t.activity ?? []).map(a => ` ${KINDS.activity.indexOf(a.kind)}`).join('')
      + ` ${(t.steers ?? []).length}` + (t.steers ?? []).map(s => ` ${s.delivery?.length ?? 0}`).join('');
    if (/ -1( |$)/.test(wire)) throw new Error(`case ${i}: unknown kind`);
    return `${wire}\t${api.sawExternal(t) ? 1 : 0}${api.unattendedScreen(t) ? 1 : 0}`;
  }
  if (c.op === 'O') {
    const out = api.outcomeDetailI18n(JSON.parse(text));
    return `O ${hexOf(text)}\t${out === undefined ? '~' : hexOf(JSON.stringify(out))}`;
  }
  throw new Error('op ' + c.op);
}

const cases = JSON.parse(readFileSync(data, 'utf8'));
const lines = cases.map((c, i) => answer(i, c));
console.log(lines.join('\n'));
console.error(`KD-1 cases (spec text differs from JS, same after JSON.parse): ${kd1}`);
