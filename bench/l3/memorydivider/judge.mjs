import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { runInNewContext } from 'node:vm';

const [source, seed, count] = process.argv.slice(2);
const lines = readFileSync(source, 'utf8').split(/\r?\n/);
const declarations = [lines[36], ...lines.slice(88, 94)].join('\n');
const { markers, isBoundary } = runInNewContext(stripTypeScriptTypes(declarations) +
    '\n;({ markers: BOUNDARY_CHARS, isBoundary });');
const markerUnits = Array.from(markers, marker => marker.charCodeAt(0));

let state = Number(seed);
function next(limit) {
    state ^= state << 13;
    state ^= state >>> 17;
    state ^= state << 5;
    return (state >>> 0) % limit;
}

const cases = [];
function add(name, units, expected) {
    const actual = isBoundary(String.fromCharCode(...units));
    if (expected !== undefined && actual !== expected) {
        throw new Error(`${name}: pinned Lair returned ${actual}, expected ${expected}`);
    }
    cases.push({ name, units, actual });
}

for (const marker of markerUnits) {
    for (let length = 0; length <= 4; length++) {
        add(`marker-${marker.toString(16)}-length-${length}`, Array(length).fill(marker), length >= 3);
    }
}
add('mixed-dashes', [0x002d, 0x2013, 0x2014], false);
add('mixed-ascii', [0x002a, 0x003d, 0x005f], false);
add('fullwidth-minus', Array(3).fill(0xff0d), false);
add('leading-space', [32, 45, 45, 45], false);
add('trailing-space', [45, 45, 45, 32], false);
add('tab-and-nbsp', [9, 45, 45, 45, 0x00a0], false);
add('embedded-newline', [45, 45, 10, 45], false);
add('embedded-null', [45, 45, 0, 45], false);
add('surrogate-pair', [0xd83d, 0xde00, 0xd83d, 0xde00], false);
add('embedded-surrogate-pair', [45, 0xd83d, 0xde00, 45], false);
add('isolated-high', [45, 45, 0xd800], false);
add('isolated-low', [45, 45, 0xdfff], false);
add('uniform-high-surrogates', Array(3).fill(0xd800), false);
add('uniform-low-surrogates', Array(3).fill(0xdfff), false);

for (let i = 0; i < Number(count); i++) {
    const marker = markerUnits[next(markerUnits.length)];
    const units = Array(next(97)).fill(marker);
    const position = next(units.length || 1);
    switch (i % 8) {
        case 0:
            break;
        case 1:
            if (units.length) units[position] = markerUnits[next(markerUnits.length)];
            break;
        case 2:
            if (units.length) units[position] = next(0x10000);
            break;
        case 3:
            units.fill(next(0x10000));
            break;
        case 4:
            for (let j = 0; j < units.length; j++) units[j] = next(0x10000);
            break;
        case 5:
            if (units.length) units[position] = 0xd800 + next(0x800);
            break;
        case 6:
            units.splice(position, 0, 0xd800 + next(0x400), 0xdc00 + next(0x400));
            break;
        case 7:
            for (let j = 0; j < units.length; j++) units[j] = markerUnits[next(markerUnits.length)];
            break;
    }
    add(`seeded-${i}`, units);
}

process.stdout.write(JSON.stringify(cases));
