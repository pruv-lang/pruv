import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const paths = [
  "src/backend/delegation/followup.ts",
  "src/backend/delegation-write.ts",
  "src/shared/delegation-types.ts"
];
const blocks = [
    [0, 20, "resolveFollowup", "session, ref", [
        "export function resolveFollowup(session: Pick<Session, 'delegations'>, ref: string): { item: Delegation } | { code: 'followup-not-found' } {",
        "  if (typeof ref !== 'string') return { code: 'followup-not-found' };",
        "  const wanted = ref.trim();",
        "  if (!wanted) return { code: 'followup-not-found' };",
        "  const list = session.delegations ?? [];",
        "  const exact = list.find(item => item.id === wanted);",
        "  if (exact) return { item: exact };",
        "  if (wanted.length !== SHORT_ID_CHARS) return { code: 'followup-not-found' };",
        "  const matched = list.filter(item => item.id.startsWith(wanted));",
        "  return matched.length === 1 ? { item: matched[0] } : { code: 'followup-not-found' };",
        "}",
    ]],
    [0, 45, "nextAttempt", "list, prior", [
        "export function nextAttempt(list: readonly Delegation[], prior: Delegation): { attempt: number; retryOf: string } {",
        "  const origin = originOf(prior);",
        "  const largest = list.filter(entry => originOf(entry) === origin).reduce((top, entry) => Math.max(top, entry.attempt ?? FIRST_ATTEMPT), FIRST_ATTEMPT);",
        "  return { attempt: Math.max(largest, prior.attempt ?? FIRST_ATTEMPT) + 1, retryOf: origin };",
        "}",
    ]],
    [0, 56, "retryLineage", "list, earlierId", [
        "export function retryLineage(list: readonly Delegation[], earlierId: string | undefined): RetryLineage | undefined {",
        "  const earlier = earlierId === undefined ? undefined : list.find(entry => entry.id === earlierId);",
        "  if (!earlier) return undefined;",
        "  return { ...nextAttempt(list, earlier), ...(earlier.followupOf !== undefined ? { followupOf: earlier.followupOf } : {}),",
        "    ...(earlier.followupCount !== undefined ? { followupCount: earlier.followupCount } : {}) };",
        "}",
    ]],
    [0, 67, "supersededIds", "list", [
        "export function supersededIds(list: readonly Delegation[]): Set<string> {",
        "  const superseded = new Set<string>();",
        "  const top = new Map<string, number>();",
        "  for (const entry of list) {",
        "    if (entry.followupOf !== undefined) superseded.add(entry.followupOf);",
        "    top.set(originOf(entry), Math.max(top.get(originOf(entry)) ?? 0, entry.attempt ?? FIRST_ATTEMPT));",
        "  }",
        "  for (const entry of list) if ((top.get(originOf(entry)) ?? 0) > (entry.attempt ?? FIRST_ATTEMPT)) superseded.add(entry.id);",
        "  return superseded;",
        "}",
    ]],
    [0, 79, "latestInLineage", "session, item, superseded", [
        "export function latestInLineage(session: Pick<Session, 'delegations'>, item: Delegation, superseded?: ReadonlySet<string>): Delegation {",
        "  const list = session.delegations ?? [];",
        "  const done = superseded ?? supersededIds(list);",
        "  const seen = new Set<string>([item.id]);",
        "  let latest = item;",
        "  while (done.has(latest.id)) {",
        "    const from = latest;",
        "    const next = list.find(other => !seen.has(other.id) && (other.followupOf === from.id || (originOf(other) === originOf(from) && (other.attempt ?? FIRST_ATTEMPT) > (from.attempt ?? FIRST_ATTEMPT))));",
        "    if (!next) return latest;",
        "    seen.add(next.id);",
        "    latest = next;",
        "  }",
        "  return latest;",
        "}",
    ]],
    [0, 102, "followupRefusal", "session, item, live", [
        "export function followupRefusal(session: Pick<Session, 'delegations'>, item: Delegation, live: { applying: boolean; unknownCleared: boolean; superseded?: ReadonlySet<string> }): { code: FollowupRefusal; latest?: string } | undefined {",
        "  if (item.mode === 'command') return { code: 'followup-mode' };",
        "  const superseded = live.superseded ?? supersededIds(session.delegations ?? []);",
        "  if (superseded.has(item.id)) return { code: 'followup-superseded', latest: latestInLineage(session, item, superseded).id };",
        "  if (item.status === 'running' || live.applying) return { code: 'followup-busy' };",
        "  if (item.status === 'unknown' && !live.unknownCleared) return { code: 'followup-busy' };",
        "  // \uc815\ub9ac \uc2e4\ud328 \ud6c4\ubcf4\uc758 \uc0ac\ubcf8\uc774 \ub0a8\uc544 \uc788\uc73c\uba74 \ub2e4\ub978 \ud6c4\ubcf4\ub97c \uc801\uc6a9\ud55c \ub4a4(\uacb0\ub9d0 \uc788\uc74c)\uc5d0\ub3c4 \ub9c9\ub294\ub2e4(\ub2e4\uc2dc \ub9e1\uae30\uae30 retryReapRefusal \uacfc \uac19\uc740 \uae30\uc900).",
        "  if (item.mode === 'write' && ((hasChangedCandidate(item) && !item.write?.outcome) || keptReapFailed(item))) return { code: 'write-pending' };",
        "  if ((item.followupCount ?? 0) >= FOLLOWUP_LIMIT) return { code: 'chain-limit' };",
        "  return undefined;",
        "}",
    ]],
    [0, 115, "followupFields", "prev", [
        "export function followupFields(prev: Delegation): { followupOf: string; followupCount: number } {",
        "  return { followupOf: prev.id, followupCount: (prev.followupCount ?? 0) + 1 };",
        "}",
    ]],
    [0, 188, "unknownCleared", "item", [
        "export function unknownCleared(item: Pick<Delegation, 'mode' | 'unknownReleasedAt' | 'unknownProcess'>): boolean {",
        "  return item.mode === 'write' || Boolean(item.unknownReleasedAt) || item.unknownProcess === 'gone';",
        "}",
    ]],
    [0, 202, "baseCandidate", "prev, attempts", [
        "export function baseCandidate(prev: Pick<Delegation, 'mode' | 'write'>, attempts: readonly DelegationAttempt[]): { chosen?: DelegationAttempt; applied: boolean } {",
        "  if (prev.mode !== 'write') return { applied: false };",
        "  const outcome = prev.write?.outcome;",
        "  const applied = outcome?.kind === 'applied' ? attempts.find(attempt => attempt.id === outcome.attemptId) : undefined;",
        "  return { chosen: applied ?? attempts[0], applied: applied !== undefined };",
        "}",
    ]],
    [0, 265, "retryUnknownRefusal", "item", [
        "export function retryUnknownRefusal(item: Pick<Delegation, 'mode' | 'unknownReleasedAt' | 'unknownProcess'>): WireText | undefined {",
        "  if (unknownCleared(item)) return undefined;",
        "  const alive = item.unknownProcess === 'alive';",
        "  return wire(item.mode === 'command' ? (alive ? 'wireWork.retry.unknownAlive' : 'wireWork.retry.unknownUnchecked')",
        "    : (alive ? 'wireWork.retry.unknownWorkerAlive' : 'wireWork.retry.unknownWorkerUnchecked'));",
        "}",
    ]],
    [0, 273, "keptReapFailed", "item", [
        "function keptReapFailed(item: Pick<Delegation, 'write'>): boolean {",
        "  return Boolean(item.write?.attempts.some(attempt => attempt.reapFailed && attempt.place));",
        "}",
    ]],
    [0, 278, "retryReapRefusal", "item", [
        "export function retryReapRefusal(item: Pick<Delegation, 'mode' | 'write'>): WireText | undefined {",
        "  return item.mode === 'write' && keptReapFailed(item) ? wire('wireWork.retry.reapFailed') : undefined;",
        "}",
    ]],
    [0, 283, "remainingFollowups", "item", [
        "export function remainingFollowups(item: Pick<Delegation, 'followupCount' | 'mode'>): number {",
        "  if (item.mode === 'command') return 0;",
        "  return Math.max(0, FOLLOWUP_LIMIT - (item.followupCount ?? 0));",
        "}",
    ]],
    [0, 95, "hasChangedCandidate", null, [
        "const hasChangedCandidate = (item: Pick<Delegation, 'write'>): boolean => (item.write?.attempts ?? []).some(applicableCandidate);",
    ]],
    [0, 42, "originOf", null, [
        "const originOf = (item: Pick<Delegation, 'id' | 'retryOf'>): string => item.retryOf ?? item.id;",
    ]],
    [0, 17, "SHORT_ID_CHARS", null, [
        "const SHORT_ID_CHARS = 8;",
    ]],
    [1, 911, "applicableCandidate", "attempt", [
        "export function applicableCandidate(attempt: Pick<DelegationAttempt, 'status' | 'blocked' | 'filesError' | 'files' | 'reapFailed'>): boolean {",
        "  return attempt.status === 'completed' && !attempt.blocked && !attempt.reapFailed && !attempt.filesError && Boolean(attempt.files?.length);",
        "}",
    ]],
    [2, 414, "FIRST_ATTEMPT", null, [
        "export const FIRST_ATTEMPT = 1;",
    ]],
    [2, 411, "FOLLOWUP_LIMIT", null, [
        "export const FOLLOWUP_LIMIT = 2;",
    ]],
    [2, 234, "DelegationMode", null, [
        "export type DelegationMode = 'research' | 'generate' | 'command' | 'write' | 'check';",
    ]],
    [2,82,"DelegationStatus",null,["export type DelegationStatus = 'running' | 'completed' | 'failed' | 'timeout' | 'stopped' | 'interrupted' | 'unknown';"]]
];
const [copy, inputs] = process.argv.slice(2);
const files = paths.map(path => readFileSync(join(copy, path), 'utf8').split('\n'));
const declarations = [];
for (const [file, line, name, params, expected] of blocks) {
    const actual = files[file].slice(line - 1, line - 1 + expected.length);
    for (const [offset, text] of expected.entries()) {
        assert.equal(actual[offset], text, `${paths[file]}:${line + offset}`);
    }
    if (params !== null) {
        declarations.push(`function ${name}(${params}) {\n${actual.slice(1).join('\n').replaceAll('Set<string>', 'Set').replaceAll('Map<string, number>', 'Map')}`);
    } else if (name === 'originOf' || name === 'hasChangedCandidate') {
        declarations.push(actual[0].replace(/\(item: .*\): \w+ =>/, '(item) =>'));
    } else if (!name.startsWith('Delegation')) {
        declarations.push(actual[0].replace(/^export /, ''));
    }
}
const oracle = Function('wire', declarations.join('\n') +
    '\nreturn {' + blocks.filter(([, , name]) => !name.startsWith('Delegation')).map(b => b[2]).join(',') + '};')(key => key);
const modes = ['research', 'generate', 'command', 'write', 'check'];
const statuses = ['running', 'completed', 'failed', 'timeout', 'stopped', 'interrupted', 'unknown'];
const processes = [undefined, 'alive', 'gone', 'unchecked'];
const codes = [undefined, 'followup-not-found', 'followup-fixed', 'followup-mode',
    'followup-superseded', 'followup-busy', 'write-pending', 'chain-limit'];
const retryCodes = [undefined, ...['unknownAlive', 'unknownUnchecked', 'unknownWorkerAlive',
    'unknownWorkerUnchecked'].map(key => 'wireWork.retry.' + key)];

const num = v => Number(v);
const hex = s => Buffer.from(s ?? '', 'utf8').toString('hex') || '-';
const vec = (xs, encode) => xs.map(encode).join(',') || '~';
const flatten = xs => xs.map(v => num(v)).join(',');
for (const c of JSON.parse(readFileSync(inputs, 'utf8'))) {
    const records = c.records.map(([id, retryOf, followupOf, attempt]) => ({ id,
        retryOf: retryOf ?? undefined, followupOf: followupOf ?? undefined, attempt: attempt ?? undefined }));
    const session = { delegations: records };
    const attempts = c.candidates.map(([id, reapFailed, place, status, blocked, filesError, files]) =>
        ({id, reapFailed, place: place ? {} : undefined, status: statuses[status], blocked, filesError,
            files: files ? [{}] : []}));
    const outcome = [undefined, {kind: 'applied', attemptId: c.applied}, {kind: 'discarded'}][c.outcome];
    const props = {mode: modes[c.mode], status: statuses[c.status], unknownReleasedAt: c.release || undefined,
        unknownProcess: processes[c.process], write: {attempts, outcome}, followupCount: c.count ?? undefined};
    const [itemIndex, hasRef] = [c.item, c.earlier !== null];
    const item = Object.assign(records[itemIndex] ?? {}, props);
    const hasChanged = oracle.hasChangedCandidate(item);
    const done = oracle.supersededIds(records);
    const live = {applying: c.applying, unknownCleared: c.cleared};
    const found = oracle.resolveFollowup(session, c.reference);
    let resolved = records.indexOf(found.item);
    if (Object.hasOwn(c, 'specResolve')) {
        const wanted = c.reference.replace(/^[\x09-\x0d ]+|[\x09-\x0d ]+$/g, '');
        const exact = records.findIndex(record => record.id === wanted);
        const prefixes = records.map((record, i) => record.id.startsWith(wanted) ? i : -1).filter(i => i >= 0);
        const ascii = !wanted ? -1 : exact >= 0 ? exact : wanted.length === 8 && prefixes.length === 1 ? prefixes[0] : -1;
        assert.equal(ascii, c.specResolve);
        assert.equal(resolved, c.lairResolve);
        resolved = ascii;
    }
    const earlier = oracle.retryLineage(records, hasRef ? c.earlier : undefined);
    const earlierIndex = hasRef ? records.findIndex(record => record.id === c.earlier) : -1;
    const flags = records.map(record => done.has(record.id));
    const base = oracle.baseCandidate(item, attempts);
    const refusal = oracle.followupRefusal(session, item, {...live,
        superseded: new Set(c.superseded ? [item.id] : [])});
    const full = itemIndex < 0 ? undefined : oracle.followupRefusal(session, item, live);
    const latest = itemIndex < 0 ? -1 : records.indexOf(oracle.latestInLineage(session, item));
    const specValues = {resolved, earlier: earlierIndex, latest, flags};
    for (const [key, expected] of Object.entries(c.spec ?? {})) {
        assert.deepEqual(specValues[key], expected, `fixture ${key}`);
    }
    const want = [oracle.FIRST_ATTEMPT, oracle.FOLLOWUP_LIMIT, oracle.SHORT_ID_CHARS,
        resolved, earlierIndex, earlier?.attempt ?? 0, ...flags, latest,
        itemIndex < 0 ? 0 : oracle.nextAttempt(records, item).attempt,
        oracle.keptReapFailed(item), codes.indexOf(refusal?.code),
        codes.indexOf(full?.code), full?.code === 'followup-superseded' ? latest : -1,
        oracle.followupFields(item).followupCount, oracle.unknownCleared(item),
        attempts.indexOf(base.chosen), base.applied, retryCodes.indexOf(oracle.retryUnknownRefusal(item)),
        Boolean(oracle.retryReapRefusal(item)), oracle.remainingFollowups(item)];
    const wire = [vec(records.map(r => r.id), hex), vec(records.map(r => r.retryOf), hex),
        vec(records.map(r => r.retryOf !== undefined), num), vec(records.map(r => r.followupOf), hex),
        vec(records.map(r => r.followupOf !== undefined), num), vec(records.map(r => r.attempt ?? oracle.FIRST_ATTEMPT), num),
        hex(c.reference), hex(c.earlier), num(hasRef), itemIndex, c.mode, c.status, num(c.applying),
        num(c.cleared), num(hasChanged), num(outcome !== undefined), num(c.superseded),
        vec(attempts.map(a => a.reapFailed), num), vec(attempts.map(a => Boolean(a.place)), num),
        num(c.count !== null), c.count ?? 0, hex(c.release), c.process, c.outcome, hex(c.applied),
        vec(attempts.map(a => a.id), hex)];
    console.log(flatten(want) + '\t' + wire.join(' '));
}
