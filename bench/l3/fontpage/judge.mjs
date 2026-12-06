import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import vm from 'node:vm';

const [copy, caseFile] = process.argv.slice(2);
const fixture = readFileSync(new URL('./lair-lines.ts', import.meta.url), 'utf8');
const sections = fixture.replaceAll('\r\n', '\n').split(/^\/\/ @source /m);
assert.equal(sections.shift(), '');
assert.equal(sections.length, 3);
const [pageSource, normalizeSource, filterSource] = sections.map(section => {
    const newline = section.indexOf('\n');
    const [, path, first, last] = /^(\S+) (\d+)-(\d+)$/.exec(section.slice(0, newline));
    const lines = section.slice(newline + 1).replace(/\n$/, '').split('\n');
    assert.equal(lines.length, Number(last) - Number(first) + 1);
    const pinned = readFileSync(join(copy, path), 'utf8').replaceAll('\r\n', '\n').split('\n');
    lines.forEach((line, i) => assert.equal(line, pinned[Number(first) + i - 1], path + ':' + (Number(first) + i)));
    return lines.join('\n');
});

const strip = source => stripTypeScriptTypes(source).replace(/^export /gm, '');
const normalize = vm.runInNewContext(strip(normalizeSource) + '\nnormalizeLocalFontName;');
let families;
let pageInput;
const sandbox = vm.createContext({
    normalizeLocalFontName: name => normalize(name),
    localFontFamilies: async () => families,
    themeToken: key => key === 'sample' ? { kind: 'font' } : undefined,
    observePage: (start, size) => { pageInput = { start, size }; },
});
const pageBoundary = '  const families = await localFontFamilies();';
assert.equal(pageSource.split(pageBoundary).length, 2);
const api = vm.runInContext(strip(pageSource.replace(pageBoundary, '  observePage(start, size);\n' + pageBoundary)
    + '\n' + filterSource) + '\n({fontNameKey, hasInstalledFont, localFontsPage, missingLocalFonts});', sandbox);

async function page(offset, limit, total) {
    families = Array.from({ length: total }, (_, i) => 'Family ' + i);
    return api.localFontsPage(offset, limit);
}

const asciiKey = name => name.replace(/^[\x09-\x0d ]+|[\x09-\x0d ]+$/g, '').replace(/[A-Z]/g, ch => ch.toLowerCase());
for (const [row, input, lair, ascii] of [
    ['KD-1', 'ÉCOLE', 'école', 'École'],
    ['KD-2', '\u00a0Arial\u00a0', 'arial', '\u00a0arial\u00a0'],
    ['KD-2', 'Cafe\u0301', 'café', 'cafe\u0301'],
]) {
    assert.equal(api.fontNameKey(input), lair, row);
    assert.equal(asciiKey(input), ascii, row);
    assert.notEqual(lair, ascii, row);
}
assert.equal(api.hasInstalledFont(['École'], 'école'), true);
assert.equal(api.hasInstalledFont(['Cafe\u0301'], 'Café'), true);
assert.equal(api.hasInstalledFont(['\u00a0Arial'], 'Arial'), true);
for (const offset of [1e100, Number.MAX_VALUE]) {
    const result = await page(offset, 500, 1);
    assert.equal(result.offset, offset);
    assert.equal(result.fonts.length, 0);
    assert.equal(Object.hasOwn(result, 'nextOffset'), false);
}
assert.equal((await page(undefined, undefined, 101)).nextOffset, 100);
console.error('Node-only specs: KD-1/KD-2, huge offsets, and default page inputs');

const numberOrNaN = value => value === null ? NaN : value;
async function verdict(entry, args) {
    switch (entry) {
    case 'page_start':
        return (await page(numberOrNaN(args[0]), 100, 0)).offset;
    case 'page_size':
        await page(0, numberOrNaN(args[0]), 0);
        return pageInput.size;
    case 'page_next': {
        const [start, shown, total, size] = args;
        const result = await page(start, size, total);
        assert.equal(result.total, total);
        assert.equal(result.offset, start);
        assert.equal(result.fonts.length, shown);
        return result.nextOffset ?? -1;
    }
    case 'font_key': {
        const result = api.fontNameKey(args[0]);
        return 'x' + Buffer.from(result).toString('hex');
    }
    case 'font_has':
        return Number(api.hasInstalledFont(...args));
    case 'absent': {
        const [installed, key] = args;
        families = installed;
        const result = await api.missingLocalFonts({ sample: [{ local: key }] });
        return Number(result.has('sample'));
    }
    default:
        throw new Error('Unknown entry ' + entry);
    }
}

for (const [entry, ...args] of JSON.parse(readFileSync(caseFile, 'utf8'))) {
    console.log(await verdict(entry, args));
}
