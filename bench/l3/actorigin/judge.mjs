import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { stripTypeScriptTypes } from 'node:module';
import vm from 'node:vm';

const [copy, casesFile] = process.argv.slice(2);
const relativePath = 'src/desktop/app-action-origin.ts';
const excerpt = fs.readFileSync(new URL('./lair-lines.ts', import.meta.url), 'utf8');
const pinned = fs.readFileSync(path.join(copy, relativePath), 'utf8');
const lines = pinned.replaceAll('\r\n', '\n').split('\n');
const header = '// @source src/desktop/app-action-origin.ts 15-17, 31-58\n';
assert.equal(excerpt.replaceAll('\r\n', '\n'),
    header + lines.slice(14, 17).join('\n') + '\n\n' + lines.slice(30, 58).join('\n') + '\n');

const sandbox = vm.createContext({
    WINDOW_ORIGIN: { kind: 'window' },
    wire: key => ({ key }),
});
// The wrapper opened on line 31 closes on line 59.
const source = excerpt.replaceAll('export function ', 'function ') + '}\n';
vm.runInContext(stripTypeScriptTypes(source), sandbox);

function windowCode(hasPage) {
    const result = sandbox.windowOrigin(hasPage ? { pageId: 42 } : null);
    assert.equal(result.kind, 'window');
    if ('pageId' in result) {
        assert.equal(result.pageId, 42);
        return 1;
    }
    return 0;
}

const refusals = new Map([
    ['wireDoor.appAction.originNotConnected', 1],
    ['wireDoor.appAction.originPersonDevice', 2],
    ['wireDoor.appAction.originViewOnly', 3],
]);

function originVerdict(viaLocal, hostOn, hasState, hasDevice, deviceRevoked,
    hasLive, liveRevoked, webCredential, lastRevZero, hasPerson, deviceFull, liveFull) {
    const deviceId = 'target';
    const device = {
        deviceId, name: 'Target', kind: 'phone',
        revokedAt: deviceRevoked ? 1 : undefined,
        webCredential: webCredential ? 'credential' : undefined,
        personId: hasPerson ? 'participant' : undefined,
        permission: deviceFull ? 'full' : 'view',
    };
    const live = {
        deviceId, registryEpoch: 2, keyHash: 'live-key',
        revokedAt: liveRevoked ? 1 : undefined,
        permission: liveFull ? 'full' : 'view',
    };
    const state = {
        deviceAuth: new Map(hasLive ? [[deviceId, live]] : []),
        lastAuthRevision: lastRevZero ? 0 : 1,
        registryEpoch: 1,
    };
    const devices = [{ deviceId: 'other' }, ...(hasDevice ? [device] : [])];
    const remote = { status: { state: hostOn ? 'on' : 'off', devices } };
    const resolve = sandbox.createAppActionOrigin({
        remoteHost: () => hostOn || hasDevice ? remote : undefined,
        doorEpochs: { state: () => hasState ? state : undefined, instanceId: () => 1 },
    });
    const result = resolve(viaLocal ? { via: 'local' } : { via: 'remote', deviceId }, 'call');
    if ('refused' in result) {
        const code = refusals.get(result.refusedI18n.key);
        assert.notEqual(code, undefined, result.refusedI18n.key);
        return code;
    }
    if (result.kind === 'window') return 0;
    assert.equal(result.kind, 'remote');
    assert.equal(typeof result.ctx.keyHash, 'string');
    return result.ctx.keyHash === '' ? 5 : 4;
}

const handlers = new Map([
    ['window_origin_code', windowCode],
    ['origin_verdict', originVerdict],
]);
const results = JSON.parse(fs.readFileSync(casesFile, 'utf8')).map(([entry, ...flags]) => {
    assert.ok(flags.every(flag => flag === 0 || flag === 1));
    const handler = handlers.get(entry);
    assert.ok(handler && handler.length === flags.length, entry);
    return handler(...flags.map(Boolean));
});
process.stdout.write(results.join('\n') + '\n');
