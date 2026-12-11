import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';

const commit = '351386e5da2f1772219758259002f02ea099e1b4';
const path = 'src/renderer/file-library-list.ts';
const sha256 = '49c4ab46e4f0effdbc2db2dbec09b8ab884e445e5716593ab7c16d7d8f566121';
const [seedArg, countArg, copy] = process.argv.slice(2);
const seed = Number(seedArg);
const count = Number(countArg);
assert(Number.isInteger(seed) && seed >= 0 && seed <= 0xffffffff);
assert(Number.isSafeInteger(count) && count >= 20_000);
const source = copy
    ? readFileSync(join(copy, path))
    : execFileSync('git', ['-C', process.env.LAIR_REPO ?? join(homedir(), 'Projects/lair'),
        'show', commit + ':' + path]);
assert.equal(createHash('sha256').update(source).digest('hex'), sha256, 'full source pin');
const lines = source.toString('utf8').split('\n');
assert.equal(lines[200].trim(), 'const keep = new Set<string>();');
const render = new Function('top', 'height', 'hostTop', 'stride', 'cols', 'layout', 'items',
    'entries', 'drop', 'document', 'HTMLElement', 'host', 'indexByKey', [
        ...lines.slice(59, 61),
        lines[96],
        'let lastHeight;',
        ...lines.slice(175, 200).map(line => line
            .replace('render(top: number, height: number)', 'render(top, height)')
            .replace('const wanted: number[]', 'const wanted')
            .replace('let row: HTMLElement', 'let row')),
        'return wanted;',
        '}',
        'return render(top, height);',
    ].join('\n'));

class HTMLElement {
    constructor(parentElement = null, key) {
        this.parentElement = parentElement;
        this.dataset = key === undefined ? {} : { key };
    }

    contains(element) {
        for (let node = element; node; node = node.parentElement) {
            if (node === this) return true;
        }
        return false;
    }
}

function oracle({ top, height, hostTop, stride, cols, mode, n, focus, activeKind }) {
    const host = new HTMLElement();
    const row = new HTMLElement(host, focus === undefined ? undefined : '0');
    const child = new HTMLElement(new HTMLElement(row, 'child'), 'child');
    const active = {
        none: null,
        nonElement: { parentElement: host, dataset: { key: '0' } },
        outside: new HTMLElement(null, '0'),
        host,
        direct: row,
        nested: child,
        noKey: new HTMLElement(host),
        missingKey: new HTMLElement(host, 'missing'),
    }[activeKind];
    const keys = new Map([['0', focus], ['child', 0]]);
    const lookups = [];
    const indexByKey = {
        get(key) {
            lookups.push(key);
            return keys.get(key);
        },
    };
    const entries = new Map([['stale1', {}], ['stale2', {}]]);
    const dropped = [];
    let focusReads = 0;
    const document = {
        get activeElement() {
            assert(n > 0, 'empty render read focus');
            focusReads++;
            return active;
        },
    };
    const result = render(top, height, hostTop, stride, cols, { mode }, { length: n },
        entries, (key, entry) => {
            assert.equal(entries.get(key), entry);
            dropped.push(key);
            entries.delete(key);
        }, document, HTMLElement, host, indexByKey);
    if (n === 0) {
        assert.equal(result, undefined);
        assert.deepEqual(dropped, ['stale1', 'stale2']);
        assert.equal(entries.size, 0);
        assert.equal(focusReads, 0);
        assert.deepEqual(lookups, []);
        return [];
    }
    assert.deepEqual(dropped, []);
    assert.equal(focusReads, 1);
    assert.deepEqual(lookups, activeKind === 'missingKey' ? ['missing']
        : ['direct', 'nested'].includes(activeKind) && focus !== undefined ? ['0'] : []);
    return result;
}

const fixed = {
    n: 10, mode: 'grid', cols: 3, stride: 10, hostTop: 0, top: 0, height: 0,
};
const cases = [];
function add(name, input, expected, activeKind = input.focus === undefined ? 'none' : 'nested') {
    const actual = oracle({ ...input, activeKind });
    const resolved = input.n && ['direct', 'nested'].includes(activeKind) ? input.focus : undefined;
    if (expected !== undefined) assert.deepEqual(actual, expected, name);
    cases.push({ name, input: [input.top, input.hostTop, input.height, input.stride, input.n,
        input.cols, input.mode, resolved ?? '-'].join(' '), expected: actual });
}

add('empty cleanup', { ...fixed, n: 0, focus: 0 }, []);
add('above, focused', { ...fixed, top: -100, height: 10, focus: 5 }, [5]);
add('above, unfocused', { ...fixed, top: -100, height: 10 }, []);
add('below, focused before', { ...fixed, top: 100, height: 10, focus: 2 }, [2, 9]);
add('below, focus in final item', { ...fixed, top: 100, focus: 9 }, [9]);
add('exact grid boundary', { ...fixed, top: 20 }, [3, 4, 5, 6, 7, 8, 9]);
add('just below grid boundary', { ...fixed, top: 19.999999999999996 }, [0, 1, 2, 3, 4, 5, 6, 7, 8]);
add('fractional grid, focused after', { ...fixed, stride: 3.25, hostTop: 0.5, top: 3.75, focus: 9 },
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9], 'direct');
add('list overscan', { ...fixed, mode: 'list', cols: 1, n: 20, top: 100, focus: 10 },
    [6, 7, 8, 9, 10, 11, 12, 13, 14]);
add('subpixel negative floor', { ...fixed, top: -10.000000000000002 }, []);
add('one item in a partial row', { ...fixed, n: 1, cols: 8 }, [0]);
for (const kind of ['none', 'nonElement', 'outside', 'host', 'noKey', 'missingKey']) {
    add('ignored active element: ' + kind, { ...fixed, focus: 9 }, [0, 1, 2, 3, 4, 5], kind);
}

// 32-bit LCG. Fixed fixtures cover one-ULP boundaries independently of the random mix.
let state = seed;
function integer(limit) {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return Math.floor(state / 0x100000000 * limit);
}
for (let i = 0; i < count; i++) {
    const mode = integer(2) ? 'list' : 'grid';
    const cols = mode === 'list' ? 1 : 1 + integer(32);
    const n = i % 257 === 0 ? 4096 : integer(193);
    const stride = (1 + integer(512)) / 8;
    const hostTop = (integer(2049) - 1024) / 8;
    const viewRow = integer(Math.ceil(n / cols) + 35) - 17;
    const top = hostTop + viewRow * stride + (integer(3) - 1) / 1024;
    const height = i % 5 === 0 ? 0 : integer(1025) / 8;
    const focus = n && integer(4) ? integer(n) : undefined;
    add('seed case ' + i, { n, mode, cols, stride, hostTop, top, height, focus });
}
console.log(JSON.stringify(cases));
