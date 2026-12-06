import assert from 'node:assert/strict';
import fs from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import path from 'node:path';
import vm from 'node:vm';

const [copy, caseFile] = process.argv.slice(2);
const read = file => fs.readFileSync(file, 'utf8').replaceAll('\r\n', '\n');
const autofill = read(path.join(copy, 'src/desktop/browser/autofill.ts')).split('\n');
const ranges = [[220, 220], [445, 495], [505, 517], [532, 533]];
const source = ranges.map(([first, last]) => autofill.slice(first - 1, last).join('\n')).join('\n\n');
const origins = read(path.join(copy, 'src/shared/browser-origins.ts')).trimEnd().split('\n');
const limits = origins.length === 1 ? origins[0] : origins[49];
assert.equal(read(new URL('./lair-lines.ts', import.meta.url)),
    '// @source src/desktop/browser/autofill.ts 220, 445-495, 505-517, 532-533\n' + source +
    '\n\n// @source src/shared/browser-origins.ts 50\n' + limits + '\n');

const oracle = vm.createContext({});
const script = new vm.Script(stripTypeScriptTypes(
    'type Params = Record<string, unknown>;\n' + limits.replace(/^export /, '') + '\n' + source + '\n' +
    'Object.assign(globalThis, { readCodeMeta, maxLengthOfSig, selectOptionCount, pickCodeFields, needKinds,' +
    ' signatureLimit: SIGNATURE_LIMIT, fieldsLimit: BROWSER_FILL_LIMITS.fields });',
));
script.runInContext(oracle);

const kinds = ['name', 'given-name', 'family-name', 'organization', 'email', 'tel', 'country',
    'postal-code', 'address-level1', 'address-level2', 'address-line1', 'address-line2'];
const conversions = ['plain', 'street-lines', 'street-join', 'country-name', 'select'];

const handlers = {
    signature_limit: () => oracle.signatureLimit,
    fill_fields_limit: () => oracle.fieldsLimit,
    sig_units: sig => Math.min(sig.length, oracle.signatureLimit + 1),
    meta: text => {
        const result = oracle.readCodeMeta(text);
        if (result === null) return 'null';
        return [result.count, result.single?.e ?? '-', result.groups.map(group => group.length).join(',')].join(';');
    },
    max_length_known: sig => Number(oracle.maxLengthOfSig(sig) !== null),
    option_count: sig => oracle.selectOptionCount(sig),
    pick_code_fields: (sig, digits, lengths) => {
        const single = sig === null ? null : { sig };
        const groups = lengths.map(length => Array.from({ length }, () => ({})));
        const picked = oracle.pickCodeFields({ single, groups }, digits);
        if (picked === null) return 0;
        if (single !== null && picked.length === 1 && picked[0] === single) return 1;
        const index = groups.indexOf(picked);
        assert.ok(index >= 0);
        return index + 2;
    },
    need_kinds_mask: (conv, kind) =>
        oracle.needKinds({ conv: conversions[conv], kind: kinds[kind] }).reduce((mask, name) => {
            const bit = kinds.indexOf(name);
            assert.ok(bit >= 0, name);
            return mask | (1 << bit);
        }, 0),
};

const results = JSON.parse(read(caseFile)).map(([entry, ...args]) => handlers[entry](...args));
process.stdout.write(results.join('\n') + '\n');
