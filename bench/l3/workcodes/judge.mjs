import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { stripTypeScriptTypes } from 'node:module';
import vm from 'node:vm';

const [copy, casesPath] = process.argv.slice(2);
const ranges = [
    ['src/shared/requests/migrate.ts', 697, 697],
    ['src/backend/migrate/work-run.ts', 75, 140],
];
const expectedLines = ranges.flatMap(([file, start, end], index) => {
    const lines = fs.readFileSync(path.join(copy, file), 'utf8').split(/\r?\n/);
    assert.ok(lines.length >= end, file);
    return [...(index ? [''] : []), `// @source ${file} ${start === end ? start : `${start}-${end}`}`,
        ...lines.slice(start - 1, end)];
});
const excerpt = fs.readFileSync(new URL('./lair-lines.ts', import.meta.url), 'utf8');
assert.deepEqual(excerpt.split(/\r?\n/), [...expectedLines, '']);

function oracle(ownKeysOnly) {
    const context = vm.createContext({});
    if (ownKeysOnly) {
        vm.runInContext(`for (const key of Object.getOwnPropertyNames(Object.prototype)) {
            delete Object.prototype[key];
        }`, context);
    }
    return vm.runInContext(stripTypeScriptTypes(`
        class EngineImportError extends Error {
            constructor(code) { super(); this.code = code; }
        }
        const wireOf = e => e && e.wire;
        ${excerpt.replace('export const', 'const')}
        ({
            tables: [CODE_BY_ERROR_CODE, CODE_BY_KEY, ENGINE_IMPORT_CODES],
            codeOf, outcomeOf, itemKindOf, memoryOriginOf,
            memoryTools: [...MEMORY_TOOLS], memoryApps: [...MEMORY_APPS],
            ruleActions: RULE_ACTIONS, ruleTools: RULE_TOOLS,
            error(abort, engine, engineCode, errorCode, key, problem) {
                const e = engine ? new EngineImportError(engineCode) : { code: errorCode };
                if (abort) e.name = 'AbortError';
                e.wire = { key };
                e.problem = problem;
                return e;
            }
        });
    `), context);
}

const raw = oracle(false);
const own = oracle(true);
const prototypeKeys = [...new Set([...Object.getOwnPropertyNames(Object.prototype), '__proto__'])];
const codes = [
    '', 'no-workspace', 'folder-broad', 'folder-missing', 'folder-outside', 'project-limit',
    'not-found', 'codex-unsupported', 'grok-exists', 'grok-load-failed', 'timeout',
    'engine-missing', 'read-failed', 'busy', 'folder-refused',
];
const kinds = ['project', 'thread', 'mcp', 'rule-file', 'common-rule', 'memory'];
function codeIndex(code) {
    const i = codes.indexOf(code);
    assert.ok(i > 0, `unexpected code ${String(code)}`);
    return i;
}
function memoryCode(values, value) {
    return values.indexOf(value) + 1;
}

const rows = [];
const expected = [];
function add(entry, args, result) {
    rows.push([entry, ...args]);
    expected.push(String(result));
}
let seed = 330069;
function rand(max) {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    return seed % max;
}
const pick = values => values[(rand(0x100000000) >>> 8) % values.length];
const boundaryMisses = ['', 'missing', 'é', '💡', '\0', 'no-workspace\0', ' x '];
function noise() {
    let value = '';
    for (let i = rand(45); i > 0; i--) {
        value += pick('abcdefghijklmnopqrstuvwxyz0123456789.-_é');
    }
    return value;
}

const counts = {};
const tableKeys = own.tables.map(table => Object.keys(table));
for (const [i, table] of own.tables.entries()) {
    const report = { hits: 0, misses: 0, prototypeKeys: 0 };
    const keys = tableKeys[i];
    const names = [...keys, ...keys.flatMap(key => [key.toUpperCase(), key.slice(1), key + ' ']),
        ...boundaryMisses, ...Array.from({ length: 1000 }, noise), ...prototypeKeys];
    for (const name of names) {
        const result = table[name];
        if (prototypeKeys.includes(name)) {
            assert.notEqual(typeof raw.tables[i][name], 'string');
            assert.equal(result, undefined);
            report.prototypeKeys++;
        } else {
            assert.equal(raw.tables[i][name], result);
            report[result === undefined ? 'misses' : 'hits']++;
        }
        add('code_of', [i, name], result === undefined ? 0 : codeIndex(result));
    }
    counts[`code_of table ${i}`] = report;
}
add('code_of', [0, 'x'.repeat(1048576)], 0);
for (const table of [-1, 3, 14]) {
    for (const name of ['no-workspace', 'constructor', '']) add('code_of', [table, name], 0);
}
counts['code_of extra boundaries'] = 10;

const fallbacks = [...codes.keys()].map(String).concat([
    '-42', '-9223372036854775808', '9223372036854775807',
]);
function errorCase(abort, engine, engineCode, errorCode, key, problem, fallback, kd = false) {
    // A unique sentinel preserves every i64 fallback across the JS numeric boundary.
    const sentinel = Symbol(fallback);
    const args = [Boolean(abort), Boolean(engine), engineCode, errorCode, key, problem];
    const result = own.codeOf(own.error(...args), sentinel);
    const rawResult = raw.codeOf(raw.error(...args), sentinel);
    if (kd) {
        assert.ok(typeof rawResult === 'function' || (typeof rawResult === 'object' && rawResult));
        const expectedKd = engine ? sentinel : 'folder-missing';
        assert.equal(result, expectedKd);
    } else {
        assert.equal(rawResult, result);
    }
    add('error_code_of', [abort, engine, engineCode, errorCode, key, problem, BigInt(fallback)],
        result === sentinel ? fallback : codeIndex(result));
}
let start = rows.length;
for (const abort of [0, 1]) for (const engine of [0, 1]) {
    for (const engineCode of ['', 'unknown', ...tableKeys[2]]) {
        for (const errorCode of ['', 'unknown', ...tableKeys[0]]) {
            for (const key of ['', 'unknown', ...tableKeys[1]]) {
                for (const problem of ['', 'missing']) {
                    errorCase(abort, engine, engineCode, errorCode, key, problem, pick(fallbacks));
                }
            }
        }
    }
}
for (const fallback of fallbacks) errorCase(0, 0, '', '', '', '', fallback);
for (const key of prototypeKeys) {
    errorCase(0, 0, '', key, '', 'missing', '-42', true);
    errorCase(0, 0, '', '', key, 'missing', '-42', true);
    errorCase(0, 1, key, 'no-workspace', '', 'missing', '-42', true);
}
counts.error_code_of = rows.length - start;

function memoryCase(isObject, toolValue, appValue, display, section, invalid) {
    const text = value => typeof value === 'string' && value !== '';
    const tool = text(toolValue) ? toolValue : '';
    const app = text(appValue) ? appValue : '';
    const result = own.memoryOriginOf(isObject ? {
        tool: toolValue, app: appValue, display, section,
    } : invalid);
    const bits = { tool: 1, app: 2, display: 4, section: 8 };
    let mask = 0;
    if (result !== undefined) {
        for (const name of Object.keys(result)) {
            assert.ok(Object.hasOwn(bits, name));
            mask |= bits[name];
        }
        assert.notEqual(mask, 0);
        if (mask & 1) assert.equal(result.tool, tool);
        if (mask & 2) assert.equal(result.app, app);
        if (mask & 4) assert.equal(result.display, display);
        if (mask & 8) assert.equal(result.section, section);
    }
    add('memory_origin_of', [isObject, tool, app, Number(text(display)), Number(text(section))], mask);
}
start = rows.length;
for (const tool of [...own.memoryTools, '', 'unknown', 3]) {
    for (const app of [...own.memoryApps, '', 'unknown', {}]) {
        for (const display of ['', '표시', false]) for (const section of ['', '절', null]) {
            memoryCase(1, tool, app, display, section);
        }
    }
}
for (let i = 0; i < 2000; i++) {
    const isObject = pick([0, 1]);
    memoryCase(isObject, pick([...own.memoryTools, noise()]), pick([...own.memoryApps, noise()]),
        pick(['', 'display', 0]), pick(['', 'section', null]), pick([null, [], 3, '', undefined]));
}
counts.memory_origin_of = rows.length - start;

const others = [
    ['outcome_of', codes, name => {
        const result = own.outcomeOf(name);
        assert.ok(result === 'needs_action' || result === 'failed');
        return Number(result === 'needs_action');
    }],
    ['item_kind_of', kinds, name => {
        const code = kinds.indexOf(own.itemKindOf(name));
        assert.ok(code >= 0);
        return code;
    }],
    ['memory_tool_code', own.memoryTools, name => memoryCode(own.memoryTools, name)],
    ['memory_app_code', own.memoryApps, name => memoryCode(own.memoryApps, name)],
    ['rule_action_known', own.ruleActions, name => Number(own.ruleActions.has(name))],
    ['rule_tool_known', own.ruleTools, name => Number(own.ruleTools.has(name))],
];
for (const [entry, keys, evaluate] of others) {
    const names = [...keys, ...[...keys].map(key => key.toUpperCase()), ...boundaryMisses,
        ...prototypeKeys, ...Array.from({ length: 250 }, noise)];
    for (const name of names) add(entry, [name], evaluate(name));
    counts[entry] = names.length;
}

const token = value => typeof value === 'string' ? 's' + Buffer.from(value).toString('hex') : String(value);
fs.writeFileSync(casesPath, rows.map(row => [row[0], ...row.slice(1).map(token)].join(' ')).join('\n') + '\n');
process.stdout.write(JSON.stringify(counts) + '\n' + expected.join('\n') + '\n');
