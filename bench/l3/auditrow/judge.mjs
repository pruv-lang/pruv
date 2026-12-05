import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const [tree, fixture, ...outputs] = process.argv.slice(2);
const source = readFileSync(join(tree, 'src/backend/audit-log.ts'), 'utf8').split(/\r?\n/);
const limits = readFileSync(join(tree, 'src/backend/input-limits.ts'), 'utf8').split(/\r?\n/);
const idLine = 'export const AUDIT_ID_TEXT = /^[A-Za-z0-9._:-]{1,120}$/;';
assert.equal(limits[5], idLine, 'input-limits.ts:6');
const pinned = {
  "10": "const FILE = /^(app|door|backend)-(\\d{4})-(\\d{2})\\.jsonl$/;\nconst KEY = /^[A-Za-z][A-Za-z0-9]{0,39}$/;\nconst TEXT_MAX = 200;\nconst LIST_MAX = 20;\nexport const AUDIT_PAGE_MAX = 200;",
  "37": "function cleanActor(actor: AuditActor): AuditActor {\n  switch (actor?.kind) {\n    case 'owner-window': return { kind: 'owner-window' };\n    case 'owner-device': return AUDIT_ID_TEXT.test(actor.deviceId) ? { kind: 'owner-device', deviceId: actor.deviceId } : { kind: 'system' };\n    case 'participant': return AUDIT_ID_TEXT.test(actor.personId)\n      ? { kind: 'participant', personId: actor.personId, ...(actor.deviceId && AUDIT_ID_TEXT.test(actor.deviceId) ? { deviceId: actor.deviceId } : {}) } : { kind: 'system' };\n    case 'anonymous': return { kind: 'anonymous', via: actor.via === 'desktop' ? 'desktop' : 'web' };\n    default: return { kind: 'system' };\n  }\n}\n\nfunction cleanValue(value: AuditValue | undefined): AuditValue | undefined {\n  if (value === undefined) return undefined;\n  if (value === null || typeof value === 'boolean') return value;\n  if (typeof value === 'number') return Number.isFinite(value) ? value : null;\n  if (typeof value === 'string') return value.slice(0, TEXT_MAX);\n  if (Array.isArray(value)) return value.filter(item => typeof item === 'string').slice(0, LIST_MAX).map(item => item.slice(0, TEXT_MAX));\n  return undefined;\n}",
  "138": "const cutoffOf = (retentionDays: number, now = Date.now()): number => now - retentionDays * 24 * 60 * 60_000;\n\nexport function pruneAudit(dataDir: string, retentionDays: number, source?: AuditSource, now = Date.now()): void {\n  let names: string[];\n  try { names = readdirSync(join(dataDir, AUDIT_FOLDER)); } catch { return; }\n  const cutoff = cutoffOf(retentionDays, now);\n  for (const name of names) {\n    const match = FILE.exec(name);\n    if (!match || (source && match[1] !== source)) continue;\n    const monthEnd = Date.UTC(Number(match[2]), Number(match[3]), 1);\n    if (monthEnd <= cutoff) { try { unlinkSync(join(dataDir, AUDIT_FOLDER, name)); } catch { /* 다음 정리에서 다시 */ } }\n  }\n}",
  "154": "const newerFirst = (a: Pick<AuditEvent, 'at' | 'id'>, b: Pick<AuditEvent, 'at' | 'id'>): number => (a.at < b.at ? 1 : a.at > b.at ? -1 : a.id < b.id ? 1 : a.id > b.id ? -1 : 0);",
  "161": "  const bar = query.before ? (() => { const at = query.before!.split('|')[0]; const id = query.before!.slice(at.length + 1); return { at, id: id || '' }; })() : null;",
  "171": "      if (event?.v !== 1 || typeof event.id !== 'string' || typeof event.at !== 'string' || seen.has(event.id)) continue;\n      seen.add(event.id);\n      if (event.at < cutoff) continue;\n      // 커서 사건보다 오래된 것만(같은 시각이면 번호가 더 작은 것). 시각만 준 옛 커서는 그 시각보다 앞선 것만.\n      if (bar && (bar.id ? newerFirst(event, bar) <= 0 : event.at >= bar.at)) continue;\n      if (query.category && event.category !== query.category) continue;\n      if (query.personId && event.target?.personId !== query.personId\n        && !(event.actor.kind === 'participant' && event.actor.personId === query.personId)) continue;\n      all.push(event);",
  "183": "  const limit = Math.max(1, Math.min(AUDIT_PAGE_MAX, Math.floor(query.limit ?? AUDIT_PAGE_MAX)));\n  return { events: all.slice(0, limit), more: all.length > limit };"
};
function lines(start) {
    return pinned[start].split('\n').map((expected, offset) => {
        assert.equal(source[start + offset - 1], expected, `audit-log.ts:${start + offset}`);
        return expected;
    }).join('\n');
}

const ts = new Function(`
${idLine.replace('export ', '')}
${lines(10).replace('export ', '')}
${lines(37).replace('(actor: AuditActor): AuditActor', '(actor)')
    .replace('(value: AuditValue | undefined): AuditValue | undefined', '(value)')}
${lines(138).replace('(retentionDays: number, now = Date.now()): number', '(retentionDays, now = Date.now())')
    .replace('export function pruneAudit(dataDir: string, retentionDays: number, source?: AuditSource, now = Date.now()): void',
        'function pruneAudit(dataDir, retentionDays, source, now = Date.now())')
    .replace('let names: string[];', 'let names;')}
${lines(154).replaceAll(": Pick<AuditEvent, 'at' | 'id'>", '').replace('): number', ')')}
const AUDIT_FOLDER = '';
const join = (...parts) => parts.join('/');
let names, removed;
const readdirSync = () => names;
const unlinkSync = () => { removed = true; };
function expired(name, source, cutoff) {
    names = [name];
    removed = false;
    pruneAudit('', 0, source, cutoff);
    return removed;
}
function keep(input, query, cutoff, alreadySeen) {
    ${lines(161).replaceAll('query.before!', 'query.before')}
    const seen = new Set(alreadySeen ? [input.id] : []);
    const all = [];
    for (const event of [input]) {
        ${lines(171)}
    }
    return all.length === 1;
}
function page(query, count) {
    const all = { length: count, slice: (_, end) => end };
    ${lines(183)}
}
const more = (count, limit) => {
    const all = { length: count };
    return ${lines(183).split('more: ')[1].split(' };')[0]};
};
return { more, AUDIT_ID_TEXT, KEY, TEXT_MAX, LIST_MAX, AUDIT_PAGE_MAX, cutoffOf,
    cleanActor, cleanValue, newerFirst, expired, keep, page };
`)();

function cutWhole(s) {
    let units = 0;
    let bytes = 0;
    for (const ch of s) {
        units += ch.length;
        if (units > ts.TEXT_MAX) break;
        bytes += Buffer.byteLength(ch);
    }
    return bytes;
}

function byteOrder(a, b) {
    return -Math.sign(Buffer.compare(Buffer.from(a), Buffer.from(b)));
}

function keepSpec(seen, at, id, cutoff, before, cat, wantCat, wantPerson, target, actor) {
    if (seen || byteOrder(at, cutoff) > 0) return false;
    if (before) {
        const [barAt, ...parts] = before.split('|');
        const barId = parts.join('|');
        if ((byteOrder(at, barAt) || (barId ? byteOrder(id, barId) : 0)) <= 0) return false;
    }
    return (!wantCat || cat === wantCat) && (!wantPerson || [target, actor].includes(wantPerson));
}

function oracle([op, ...a]) {
    let expected;
    let spec;
    let difference;
    switch (op) {
    case 'text_max': expected = ts.TEXT_MAX; break;
    case 'list_max': expected = ts.LIST_MAX; break;
    case 'page_max': expected = ts.AUDIT_PAGE_MAX; break;
    case 'id_ok': expected = ts.AUDIT_ID_TEXT.test(a[0]); break;
    case 'key_ok': expected = ts.KEY.test(a[0]); break;
    case 'text_cut': {
        const raw = ts.cleanValue(a[0]);
        expected = Buffer.byteLength(raw);
        if (/[\uD800-\uDBFF]$/.test(raw)) {
            spec = cutWhole(a[0]);
            difference = 'surrogate-cut';
        }
        break;
    }
    case 'value_code': {
        const [kind, finite] = a;
        const values = [undefined, null, true, finite ? 3 : Infinity, 'x'.repeat(201),
            Array.from({ length: 22 }, () => ['é'.repeat(201), 5]).flat()];
        const input = kind >= 0 && kind <= 5 ? values[kind] : {};
        const result = ts.cleanValue(input);
        expected = result === undefined ? 0 : result === input ? 1 : result === null ? 2 : typeof result === 'string' ? 3 : 4;
        if (expected === 4) {
            assert.equal(result.length, ts.LIST_MAX);
            assert.ok(result.every(item => item === 'é'.repeat(ts.TEXT_MAX)));
        }
        break;
    }
    case 'actor_code': {
        const [kind, idOk, deviceOk, desktop, missing] = a;
        const names = ['owner-window', 'owner-device', 'participant', 'anonymous'];
        const input = { kind: names[kind], via: desktop ? 'desktop' : 'web' };
        if (idOk || missing !== 'person') input.personId = idOk ? 'id' : '!';
        if (deviceOk || missing !== 'device') input.deviceId = deviceOk ? 'device' : '!';
        function code(result) {
            switch (result.kind) {
            case 'owner-window': return 0;
            case 'owner-device': return 1;
            case 'participant': return Object.hasOwn(result, 'deviceId') ? 3 : 2;
            case 'anonymous': return result.via === 'desktop' ? 4 : 5;
            default: return 6;
            }
        }
        expected = code(ts.cleanActor(input));
        if (missing) {
            spec = kind === 0 ? 0 : kind === 1 && deviceOk ? 1 :
                kind === 2 && idOk ? (deviceOk ? 3 : 2) :
                kind === 3 ? (desktop ? 4 : 5) : 6;
            difference = 'missing-actor-id';
        }
        break;
    }
    case 'cutoff_of': expected = ts.cutoffOf(...a); break;
    case 'month_expired': {
        const [name, source, cutoff] = a;
        expected = ts.expired(name, [undefined, 'app', 'door', 'backend'][source] ??
            (source === 0 ? undefined : 'other'), cutoff);
        break;
    }
    case 'newer_first':
        expected = ts.newerFirst({at: a[0], id: a[1]}, {at: a[2], id: a[3]});
        spec = byteOrder(a[0], a[2]) || byteOrder(a[1], a[3]);
        difference = 'unicode-order';
        break;
    case 'keep_event': {
        const [seen, at, id, cutoff, before, category, wantCategory, wantPerson, target, actor] = a;
        const event = { v: 1, at, id, category, target: target ? { personId: target } : undefined,
            actor: actor ? { kind: 'participant', personId: actor } : { kind: 'system' } };
        expected = ts.keep(event, { before, category: wantCategory, personId: wantPerson }, cutoff, seen);
        spec = keepSpec(...a);
        difference = 'unicode-order';
        break;
    }
    case 'page_limit': expected = ts.page({limit: a[0] ? a[1] : undefined}, 0).events; break;
    case 'page_more': expected = ts.more(...a); break;
    default: throw new Error(`unknown entry ${op}`);
    }
    return { expected: Number(expected), spec: Number(spec ?? expected), difference };
}

const cases = JSON.parse(readFileSync(fixture, 'utf8'));
const answers = cases.map(oracle);
console.log(JSON.stringify(outputs.map(path => {
    const raw = readFileSync(path, 'utf8').trim();
    const got = raw ? raw.split('\n').map(Number) : [];
    assert.equal(got.length, cases.length, path);
    const examples = [];
    const known = {};
    let differences = 0;
    for (const [i, {expected, spec, difference}] of answers.entries()) {
        if (got[i] === spec) {
            if (spec !== expected) known[difference] = (known[difference] ?? 0) + 1;
        } else {
            differences++;
            if (examples.length < 10) examples.push({case: cases[i], expected, spec, got: got[i]});
        }
    }
    return { differences, known, examples };
})));
