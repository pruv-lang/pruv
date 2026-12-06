import assert from 'node:assert/strict';
import fs from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import path from 'node:path';
import vm from 'node:vm';

const [copy, caseFile, rowFile] = process.argv.slice(2);
const relative = 'src/desktop/remote-host.ts';
const lines = fs.readFileSync(path.join(copy, relative), 'utf8').replaceAll('\r\n', '\n').split('\n');
const ranges = [[125, 125], [127, 128], [161, 164], [167, 170], [399, 407], [888, 895], [935, 945]];
const fragments = ranges.map(([start, end]) => lines.slice(start - 1, end).join('\n'));
const header = '// @source src/desktop/remote-host.ts 125, 127-128, 161-164, 167-170, 399-407, 888-895, 935-945\n';
assert.equal(fs.readFileSync(new URL('./lair-lines.ts', import.meta.url), 'utf8').replaceAll('\r\n', '\n'),
    header + fragments.join('\n\n') + '\n');

const logs = [];
const app = { isPackaged: false, commandLine: { getSwitchValue: name => {
    assert.equal(name, 'remote-debugging-port');
    return switchValue;
} } };
let switchValue;
let accepted = [];
const sandbox = vm.createContext({ app, URL, t: key => key,
    channelOrigin: item => {
        assert.equal(typeof item, 'string');
        return accepted.includes(item) ? 'accepted-origin' : null;
    },
    log: message => logs.push(message),
});
const domainFailure = fragments[6].split('\n').at(-1);
// Evaluate the pinned predicate before setOidc's host normalization.
assert.match(domainFailure, /domains\.some\(item => /);
const predicate = domainFailure.split('domains.some(item => ')[1].split(')) throw')[0];
const source = fragments.slice(0, 4).join('\n') + `
class Host {
    options = { log };
    org = { oidc: null };
    ${fragments[4]}
    ${fragments[5]}
    validate(action: unknown) {
        ${fragments[6]}
    }
}
Object.assign(globalThis, { host: new Host(), validPort, appOwnPorts, MAX_ADDRESSES,
    loopback: host => LOOPBACK_HOSTS.has(host),
    domainOk: item => !(${predicate})
});
`;
new vm.Script(stripTypeScriptTypes(source)).runInContext(sandbox);

const prefix = 'desktopRemote.host.';
const issuerKeys = [null, prefix + 'issuerCheck', prefix + 'issuerHttps'];
const textKeys = [null, ...['clientIdLength', 'labelLength', 'domainsMax', 'domainFormat'].map(key => prefix + key)];
let splits = 0;
const isHigh = code => code >= 0xd800 && code <= 0xdbff;
const isLow = code => code >= 0xdc00 && code <= 0xdfff;

function integerInput(value) {
    const n = Number(value);
    if (!Number.isInteger(n)) return [false, 0];
    const big = BigInt(n);
    const min = -(1n << 63n);
    const max = (1n << 63n) - 1n;
    return [true, big < min ? min : big > max ? max : big];
}

function trimmed(value) {
    return typeof value === 'string' ? value.trim() : '';
}

function textResult(action) {
    try {
        sandbox.host.validate(action);
        return 0;
    } catch (error) {
        const code = textKeys.indexOf(error.message);
        assert.ok(code > 0, error.message);
        return code;
    }
}

const handlers = {
    max_addresses: () => [sandbox.MAX_ADDRESSES],
    address_keep: (value, originOk) => {
        accepted = originOk ? [value] : [];
        return [sandbox.host.loadAddresses([value]).length, typeof value === 'string', originOk];
    },
    kept_count: (values, origins) => {
        accepted = origins;
        return [sandbox.host.loadAddresses(values).length,
            values.filter(value => typeof value === 'string' && origins.includes(value)).length];
    },
    log_cut_len: value => {
        accepted = [];
        logs.length = 0;
        sandbox.host.loadAddresses([value]);
        assert.equal(logs.length, 1);
        const marker = ' · ';
        const start = logs[0].indexOf(marker);
        assert.ok(start >= 0);
        const input = String(value);
        let cut = logs[0].slice(start + marker.length);
        const split = isHigh(cut.charCodeAt(cut.length - 1));
        assert.equal(split, isHigh(input.charCodeAt(199)) && isLow(input.charCodeAt(200)));
        if (split) {
            assert.equal(cut.length, 200);
            cut = cut.slice(0, -1);
            splits++;
        }
        return [Buffer.byteLength(cut), input];
    },
    valid_port: (value, fallback) => [sandbox.validPort(value, fallback), ...integerInput(value), fallback],
    app_own_port: value => {
        switchValue = value;
        return [sandbox.appOwnPorts()[0] ?? 0, ...integerInput(value)];
    },
    loopback_host: host => [Number(sandbox.loopback(host)), host],
    domain_ok: domain => [Number(sandbox.domainOk(domain)), domain],
    oidc_issuer_code: (value, packaged) => {
        const issuer = trimmed(value);
        app.isPackaged = packaged;
        const code = issuerKeys.indexOf(sandbox.host.oidcIssuerProblem(issuer));
        let url;
        try { url = new URL(issuer); } catch {}
        const protocol = url?.protocol === 'https:' ? 1 : url?.protocol === 'http:' ? 2 : 0;
        return [code, Boolean(url), issuer, Boolean(url?.search), Boolean(url?.hash),
            Boolean(url?.username), Boolean(url?.password), protocol, packaged, url?.hostname ?? ''];
    },
    issuer_units: text => [Math.min(501, text.length), text],
    text_units_capped: (value, cap) => {
        const text = trimmed(value);
        return [Math.min(cap + 1, text.length), text, cap];
    },
    oidc_text_code: (clientId, label, domains) => {
        const code = textResult({ issuer: 'https://example.test', clientId, label, domains });
        assert.ok(code < 4);
        return [code, trimmed(clientId), trimmed(label), domains.length];
    },
    oidc_domains: (clientId, label, rawDomains) => {
        const code = textResult({ issuer: 'https://example.test', clientId, label, domains: rawDomains });
        const domains = [...new Set((Array.isArray(rawDomains) ? rawDomains : [])
            .map(item => String(item).trim().toLowerCase()).filter(Boolean))];
        return [code, trimmed(clientId), trimmed(label), domains.length, ...domains];
    },
};

const token = value => typeof value === 'string' ? Buffer.from(value).toString('hex') || '-' :
    typeof value === 'boolean' ? String(Number(value)) : String(value);
const rows = [];
const expected = JSON.parse(fs.readFileSync(caseFile, 'utf8')).map(([entry, ...args]) => {
    const [result, ...inputs] = handlers[entry](...args);
    assert.ok(Number.isSafeInteger(result), entry);
    rows.push([entry, ...inputs.map(token)].join(' '));
    return result;
});
assert.ok(splits > 0, 'Missing KD-PW-1 coverage');
fs.writeFileSync(rowFile, rows.join('\n') + '\n');
process.stdout.write(expected.join('\n') + '\n');
