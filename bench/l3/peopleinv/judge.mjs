import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [dir, seed = '1', count = '4000'] = process.argv.slice(2);
const read = name => readFileSync(join(dir, 'src/renderer', name + '.ts'), 'utf8').split('\n');
const people = read('people-ui'), remote = read('remote-status-text');
const cuts = [];
function cut(source, first, last = first) {
    const code = source.slice(first - 1, last).join('\n');
    cuts.push(code);
    return code;
}

const code = [
    cut(people, 71, 78), cut(people, 81), cut(people, 84, 88),
    'function reachWithFailures(remoteListenFailures) {', cut(people, 239, 251), 'return reach; }',
    cut(remote, 6, 36), 'const reach = reachWithFailures(remoteListenFailures);',
    'function visible(status) {', cut(people, 179), 'return people; }',
    'function here(status, state) {', cut(people, 179, 180), 'return here; }',
    'function projectInvites(status, state) {', cut(people, 184), 'return invites; }',
    'function candidates(people, state, NEW_PERSON) {',
    cut(people, 262, 263), 'return [candidates, state.who]; }',
    'function disabled(state, NEW_PERSON) { return ((...args) => args[2].disabled)("", () => {',
    cut(people, 288), '}',
    'function devices(person, value) {', cut(people, 305), 'return devices; }',
    'function openInvites(person, value) { const ids = [];',
    cut(people, 314), 'ids.push(invite.inviteId); } return ids; }',
    'function draw(state) { const body = { append: (...items) => output.push(...items) }; const output = [];',
    cut(people, 368, 376), '} return output; }',
].join('\n');

if (process.argv.includes('--print-cuts')) {
    console.log(JSON.stringify(cuts));
    process.exit(0);
}

// The draw wrapper observes only the nodes emitted by the selected branches.
// Host stubs are supplied as lexical dependencies. The TS modules are never imported.
const t = (key, args = {}) => key + '|' + JSON.stringify(args);
const node = (_tag, _class, text) => text;
const createdPanel = () => 'created';
const wireLocal = (translated, raw) => translated ?? raw;
const api = new Function('t', 'panesText', 'node', 'createdPanel', 'wireLocal', 'Date',
    'webOriginTunnels', 'reachableWebOrigins', 'listenFailed',
    stripTypeScriptTypes(code, { mode: 'strip' }).replace(/^export (?=function )/gm, '') +
    '\nreturn { remaining, identityText, deviceCountText, visible, here, projectInvites, reachWithFailures, ' +
    'remoteListenFailures, remoteEnableNotice, remoteProblemText, candidates, disabled, devices, openInvites, draw };'
)(t, t, node, createdPanel, wireLocal,
    { parse: Number, now: () => 0 }, settings => settings.hostTunnels,
    settings => settings.hostReachable, listening => listening);

const text = s => 's' + Buffer.from(s).toString('hex');
const opt = s => s === null ? 'N' : text(s);
const vec = (items, encode = text) => [items.length, ...items.flatMap(encode)];
const list = items => vec(items).join(' ');
const flags = values => values.map(Number);
const argsOf = label => JSON.parse(label.slice(label.indexOf('|') + 1));
const ids = people => people.map(p => p.personId);
const invIds = invites => invites.map(i => i.inviteId);
const roles = ['editor', 'viewer'];
const states = ['open', 'used', 'expired', 'revoked'];
const access = item => [text(item.projectId), roles.indexOf(item.role)];
const person = p => [text(p.personId), text(p.name), Number(Boolean(p.removedAt)), Number(p.here),
    ...vec(p.access, access), ...vec(p.deviceIds)];
const invite = i => [text(i.inviteId), text(i.personId), Number(i.role !== null),
    roles.indexOf(i.role ?? 'viewer'), text(i.name), opt(i.projectId), states.indexOf(i.state)];

function row(op, args, answer, lair = answer) {
    console.log([answer, lair, [op, ...args].join(' ')].join('\t'));
}
function remaining(ms) {
    const label = api.remaining(String(ms));
    const match = /\.(expired|days|hours|minutes)(?:Left)?\|/.exec(label);
    assert(match);
    row('remaining', [Number.isNaN(ms) ? 0 : ms], match[1] === 'expired' ? 'expired' : match[1] + ':' + argsOf(label).n);
}
function identity(email, tail) {
    row('identity_text', [opt(email), text(tail)],
        text(argsOf(api.identityText({ identity: { email, subjectTail: tail } })).who));
}
function deviceCount(has, items, n, editorDevices, viewerDevices) {
    const result = argsOf(api.deviceCountText({ access: items }, has ? { policy: { connect: { editorDevices, viewerDevices } } } : null, n));
    row('device_count', [Number(has), ...vec(items, access), n, editorDevices, viewerDevices],
        result.limit === undefined ? 'plain:' + result.n : ['limited', result.n, result.limit].join(':'));
}
function filters(people, invites, project, who, newPerson, personId) {
    const state = { project: { id: project }, who };
    const status = { people, invites };
    const visible = api.visible(status);
    const [candidates, reset] = api.candidates(visible, state, newPerson);
    const candidateIds = ids(candidates);
    const packets = vec(people, person), invitePackets = vec(invites, invite);
    row('visible_people', packets, list(ids(visible)));
    row('here_people', [...packets, text(project)], list(ids(api.here(status, state))));
    row('project_invites', [...invitePackets, text(project)], list(invIds(api.projectInvites(status, state))));
    row('candidates', [...packets, text(project)], list(candidateIds));
    row('who_reset', [text(who), ...vec(candidateIds), text(newPerson)], text(reset));
    row('open_device_invites', [...invitePackets, text(personId)],
        list(api.openInvites({ personId }, status)));
}
function devices(ids, known) {
    row('device_names', [...vec(ids), ...vec(known.map(d => d.deviceId)), ...vec(known.map(d => d.name))],
        list(api.devices({ deviceIds: ids }, { devices: known })));
}
const tunnelNames = ['tailscale', 'cloudflare'];
function makeStatus(on, blocked, web, reachable, wanted, enabled, raw, localized) {
    const record = values => Object.fromEntries(tunnelNames.map((key, i) => [key, values[i]]));
    return {
        state: on ? 'on' : 'off', blocked, webOrigins: web,
        settings: { ...record(enabled.map(enabled => ({ enabled }))),
            hostTunnels: tunnelNames.filter((_, i) => wanted[i]), hostReachable: reachable },
        listening: record(raw), listeningI18n: record(localized),
    };
}
function reachKind({ blocked, warn }) {
    if (blocked) {
        const key = blocked.text.split('|')[0].split('.').at(-1);
        const kinds = { off: 'off', noWebOrigin: 'noWebOrigin', listenFailed: 'failed' };
        assert.equal(blocked.row, key === 'noWebOrigin' ? 'row-remote-address' : 'row-remote-door');
        assert(kinds[key]);
        return kinds[key];
    }
    return warn ? 'partial' : 'reachable';
}
function tunnels(on, blocked, web, reachable, wanted, enabled, raw, translated) {
    const status = makeStatus(on, blocked, web, reachable, wanted, enabled, raw, translated);
    const local = raw.map((item, i) => item ? wireLocal(translated[i], item) : null);
    const selected = status.settings.hostTunnels;
    const failure = api.remoteListenFailures(status, selected);
    row('listen_failures', [Number(on), ...flags([wanted[0], enabled[0]]), opt(local[0]),
        ...flags([wanted[1], enabled[1]]), opt(local[1])], list(failure));
    const hostReach = api.reachWithFailures((_status, tunnels) => {
        assert.deepEqual(tunnels, selected);
        return failure;
    });
    row('reach', [...flags([on, blocked]), ...vec(web), ...vec(reachable), ...vec(failure)], reachKind(hostReach(status)));
    const title = t('panes.remote.listenFailedTitle');
    row('enable_notice', [...vec(api.remoteListenFailures(status)), text(title)], opt(api.remoteEnableNotice(status)));
}
function problem(blocked, blockedText, problem) {
    row('problem_text', [Number(blocked), text(blockedText), opt(problem)],
        opt(api.remoteProblemText({ blocked: blocked ? { detail: blockedText } : null, problem })));
}
function disabled(busy, whoIsNew, name) {
    row('create_disabled', [...flags([busy, whoIsNew]), text(name)],
        String(api.disabled({ busy, who: whoIsNew ? '' : 'existing', name }, '')));
}
function draw(hasStatus, created, blocked, warn) {
    const status = hasStatus ? makeStatus(true, blocked, ['web'], ['web'], [true, false], [true, false],
        [warn ? 'error' : null, null], [null, null]) : null;
    const parts = api.draw({ status, created });
    const classification = parts.join(',').includes('workPanels.people.checking') ? 'checking'
        : parts.includes('created') ? (parts.length > 1 ? 'createdBlocked' : 'created')
        : parts.some(s => s.startsWith('workPanels.people.off|')) ? 'blocked'
        : parts.length ? 'formWarn' : 'form';
    row('device_draw', flags([hasStatus, created, blocked, warn]), classification);
}

// A reproducible 32-bit generator, including seed zero.
let rng = Number(seed) >>> 0;
function pick(n) {
    rng = (Math.imul(rng, 1664525) + 1013904223) >>> 0;
    return Math.floor(rng / 2 ** 32 * n);
}
const choose = items => items[pick(items.length)];
const bit = () => pick(2) === 1;
const spaces = ['\t', '\n', '\v', '\f', '\r', ' ', '\u00a0', '\u1680',
    ...Array.from({ length: 11 }, (_, i) => String.fromCodePoint(0x2000 + i)),
    '\u2028', '\u2029', '\u202f', '\u205f', '\u3000', '\ufeff'];
const words = ['', 'p', 'P', 'other', '한글', '😀', 'x\n|\t', '\0', 'é', 'e\u0301'];
const randomText = () => choose(words);
const randomOpt = () => bit() ? randomText() : null;
const sequence = (n, fn) => Array.from({ length: n }, (_, i) => fn(i));
const randomAccess = () => ({ projectId: randomText(), role: choose(roles) });
const makePerson = (id, removed, access) => ({ personId: id, name: '이름😀', removedAt: removed ? 'y' : null,
    here: bit(), access, deviceIds: [id] });
const makeInvite = (id, personId, projectId, state) =>
    ({ inviteId: id, personId, projectId, state, role: projectId === null ? null : choose(roles), name: '초대' });

const timeEdges = [-(2 ** 53), -1, 0, 1, 59999, 60000, 60001, 3599999, 3600000, 3600001,
    172799999, 172800000, 172800001, 30 * 86400000, 2 ** 53 - 1, 2 ** 53];
for (const ms of [...timeEdges, NaN]) remaining(ms);
for (const email of [null, '', '이메일@example.test']) for (const tail of ['', '😀']) identity(email, tail);
for (const has of [false, true]) for (const max of [-1, 0, 4]) {
    deviceCount(has, [], 0, 8, max);
    deviceCount(has, [{ role: 'viewer', projectId: '' }, { role: 'editor', projectId: 'p' }], 2, max, 6);
}
for (const name of ['', ...spaces, spaces.join(''), '\u0085', '\u180e', '\u200b', '이름', ' \u200b ']) {
    for (const busy of [false, true]) for (const isNew of [false, true]) disabled(busy, isNew, name);
}
for (let bits = 0; bits < 16; bits++) draw(...sequence(4, i => Boolean(bits & (1 << i))));
for (const on of [false, true]) for (const blocked of [false, true]) {
    for (const web of [[], ['web']]) for (const reachable of [[], ['web']]) {
        for (const raw of [[null, null], ['', ''], ['t', 'c'], [null, 'c']]) {
            tunnels(on, blocked, web, reachable, [true, true], [true, true], raw, ['', '지역화']);
        }
    }
}
for (const blocked of [false, true]) for (const s of [null, '', 'warning']) problem(blocked, '', s);
for (const n of [0, 1, 8, 32, 256]) {
    const people = sequence(n, i => makePerson(i ? 'p' + i : '', i % 3 === 1,
        sequence(i === 0 ? 1 : i % 9, j => ({ projectId: j ? 'other' : '', role: 'viewer' }))));
    const invites = [makeInvite('', '', '', 'used'), makeInvite('device', '', null, 'open'),
        makeInvite('revoked', '', null, 'revoked'), makeInvite('other', 'p', null, 'open')];
    for (const who of ['', 'p1', 'p2', 'missing', 'new']) filters(people, invites, '', who, 'new', '');
}
devices(['a', '', 'b', 'a', 'missing'], [{ deviceId: 'a', name: '' }, { deviceId: 'a', name: 'ignored' },
    { deviceId: '', name: '빈 ID' }, { deviceId: 'b', name: '😀' }]);
devices([], []);
for (let i = 0; i < Number(count); i++) {
    switch (i % 9) {
        case 0: remaining(bit() ? choose(timeEdges) + pick(3) - 1 : pick(2 ** 30)); break;
        case 1: identity(randomOpt(), randomText()); break;
        case 2: deviceCount(bit(), sequence(pick(9), randomAccess), pick(20), pick(8) - 1, pick(8) - 1); break;
        case 3: filters(sequence(pick(12), () => makePerson(randomText(), bit(), sequence(pick(9), randomAccess))),
            sequence(pick(12), () => makeInvite(randomText(), randomText(), randomOpt(), choose(states))),
            randomText(), randomText(), randomText(), randomText()); break;
        case 4: devices(sequence(pick(9), randomText),
            sequence(pick(12), () => ({ deviceId: randomText(), name: randomText() }))); break;
        case 5: tunnels(bit(), bit(), sequence(pick(5), randomText), sequence(pick(5), randomText),
            [bit(), bit()], [bit(), bit()], [randomOpt(), randomOpt()], [randomOpt(), randomOpt()]); break;
        case 6: problem(bit(), randomText(), randomOpt()); break;
        case 7: disabled(bit(), bit(), sequence(pick(5), () => choose([...spaces, ...words])).join('')); break;
        case 8: draw(bit(), bit(), bit(), bit()); break;
    }
}
