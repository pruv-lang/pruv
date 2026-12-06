import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { stripTypeScriptTypes } from 'node:module';
import vm from 'node:vm';

const [copy, casesFile] = process.argv.slice(2);
const excerpt = fs.readFileSync(new URL('./lair-lines.ts', import.meta.url), 'utf8').replaceAll('\r\n', '\n');
function pinnedSection(file, start, end) {
    const source = 'src/remote/' + file;
    const lines = fs.readFileSync(path.join(copy, source), 'utf8').replaceAll('\r\n', '\n').split('\n');
    return ['// @source ' + source + ' ' + start + '-' + end, ...lines.slice(start - 1, end)];
}
const refusalLines = pinnedSection('refusal.ts', 17, 50);
const ownerLines = pinnedSection('tailscale-cli.ts', 34, 61);
const expectedLines = [...refusalLines, ...ownerLines, ''];
const actualLines = excerpt.split('\n');
assert.equal(actualLines.length, expectedLines.length);
for (const [i, line] of expectedLines.entries()) {
    assert.equal(actualLines[i], line, 'excerpt line ' + (i + 1));
}

let known, screen, phone, binary, status;
const reasonCodes = { *[Symbol.iterator]() {} };
const sandbox = vm.createContext({
    REFUSAL_CODES: { has: () => Boolean(known) },
    REASON_CODES: reasonCodes,
    // Only the set constructed from REASON_CODES delegates membership to the host.
    Set: class extends Set {
        constructor(values) {
            super(values);
            if (values === reasonCodes) this.has = () => Boolean(phone);
        }
    },
    SCREEN_CODES: { has: () => Boolean(screen) },
    isWireText: () => false,
    wire: (key, args) => ({ key, args }),
    tailscaleBinary: () => binary,
    readTailscaleJson: async (file, args) => {
        assert.equal(file, binary);
        assert.equal(args.join(' '), 'status --json');
        if (status === undefined) throw new Error('fixture read error');
        return status;
    },
});
// Each pinned range ends one line before the final function brace.
const source = [actualLines.slice(0, refusalLines.length), actualLines.slice(refusalLines.length, -1)]
    .map(lines => [...lines, '}'].join('\n')).join('\n').replace(/^export /gm, '');
vm.runInContext(stripTypeScriptTypes(source), sandbox);
const constants = vm.runInContext('({ SYSTEM_CODE, MISSING })', sandbox);

async function owner(hasBinary, statusOk, running, tagged, hasUserId, hasLogin, login) {
    binary = hasBinary ? 'fixture-tailscale' : null;
    status = statusOk ? {
        BackendState: running ? 'Running' : 'Stopped',
        Self: { Tags: tagged ? ['tag:fixture'] : [], UserID: hasUserId ? 7 : false },
        User: { 7: { LoginName: hasLogin ? login : false } },
    } : undefined;
    return await sandbox.readTailscaleOwner();
}

const verdicts = new Map([
    ['tailscaleOwnerMissing', 1], ['tailscaleOwnerStatusUnread', 2],
    ['tailscaleOwnerNotRunning', 3], ['tailscaleOwnerTagged', 4], ['tailscaleOwnerNoUser', 5],
]);
const handlers = {
    system_code_shape: code => Number(constants.SYSTEM_CODE.test(code)),
    code_missing: code => Number(constants.MISSING.has(code)),
    refusal_kind(hasCode, codeKnown, code) {
        known = codeKnown;
        const result = sandbox.deviceRefusal(hasCode ? code : 42, 'host message', 'detail');
        if (result.detail === 'detail') return 0;
        if (result.code === 'not-found') return 1;
        assert.equal(result.code, 'rejected');
        if (result.i18n?.key === 'wireDoor.refuse.hostFailedCode') {
            assert.equal(result.i18n.args.code, code);
            return 2;
        }
        assert.equal(result.message, 'host message');
        return 3;
    },
    lower_rules(code, contract) {
        const refusal = { code };
        return Number(sandbox.lowerRulesCode(refusal, contract) !== refusal);
    },
    phone_lower(code, screenCode, phoneCode, contract) {
        screen = screenCode;
        phone = phoneCode;
        const refusal = { code };
        const result = sandbox.phoneRefusal(refusal, contract);
        assert.equal(result.code, result === refusal ? code : 'rejected');
        return Number(result !== refusal);
    },
    async owner_verdict(...args) {
        const result = await owner(...args);
        if ('login' in result) return 0;
        const code = verdicts.get(result.unknownI18n.key.split('.').at(-1));
        assert.ok(code);
        return code;
    },
    async owner_login(text) {
        const result = await owner(1, 1, 1, 0, 1, 1, text);
        if (!('login' in result)) assert.equal(result.unknownI18n.key, 'wireDoor.refuse.tailscaleOwnerNoUser');
        return 'S' + Buffer.from(result.login ?? '').toString('hex');
    },
};

for (const [entry, ...args] of JSON.parse(fs.readFileSync(casesFile, 'utf8'))) {
    console.log(await handlers[entry](...args));
}
