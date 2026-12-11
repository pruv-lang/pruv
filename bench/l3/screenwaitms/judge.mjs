import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { homedir } from 'node:os';
import { join } from 'node:path';

const [copy, seed, count, skipMutants] = process.argv.slice(2);
function verified(path, expected) {
  const bytes = copy
    ? readFileSync(join(copy, path))
    : execFileSync('git', ['-C', process.env.LAIR_REPO ?? join(homedir(), 'Projects/lair'),
      'show', `fc7754176:${path}`]);
  if (createHash('sha256').update(bytes).digest('hex') !== expected) {
    throw new Error(`Whole-file hash mismatch: ${path}`);
  }
  return bytes.toString('utf8').split('\n');
}
const logic = verified('src/logic/screen-command-wait-ms.ts',
  '6f7a7709160b1380f51f7f8b72e8d047ec7a57d5085b9561873b68060727f12c');
const wire = verified('src/shared/app-action-wire.ts',
  '248f36be7034c7cbc5dbc44c050774494f0bd1ec4ef9fac86edc73cbc334a58b');
const source = [...wire.slice(85, 88), ...logic.slice(4, 8)].join('\n').replaceAll('export ', '');
const compile = text => new Function(stripTypeScriptTypes(text) + '\nreturn screenCommandWaitMs;')();
const oracle = compile(source);
const assetGuard = "typeof call.args.assetId === 'string' && call.args.assetId";
const mutations = [
  ['trim_asset', assetGuard, assetGuard + '.trim()'],
  ['truthy_number', assetGuard, `((${assetGuard}) || (typeof call.args.assetId === 'number' && call.args.assetId))`],
  ['video_only', ` && ${assetGuard}`, ''],
  ['swap_timeouts', '? SCREEN_COMMAND_VIDEO_WAIT_MS : SCREEN_COMMAND_WAIT_MS',
    '? SCREEN_COMMAND_WAIT_MS : SCREEN_COMMAND_VIDEO_WAIT_MS'],
];
const mutants = skipMutants ? [] : mutations.map(([name, oldText, newText]) => {
  if (source.split(oldText).length !== 2) throw new Error(`Non-unique mutation site: ${name}`);
  return { name, fn: compile(source.replace(oldText, newText)), count: 0, first: null };
});
const kindOf = value => value === null ? 1 : ['undefined', 'null', 'boolean', 'number', 'string', 'object'].indexOf(typeof value);
const textOf = value => typeof value === 'string' ? value : '';
const encode = value => Buffer.from(value, 'utf8').toString('hex');
const cases = [];
function check(name, command, args, want) {
  const input = { command, args };
  const result = oracle(input);
  for (const mutant of mutants) {
    if (mutant.fn(input) !== result) {
      mutant.count++;
      mutant.first ??= name;
    }
  }
  if (want !== undefined && result !== want) throw new Error(`${name}: expected ${want}, got ${result}`);
  const media = args?.media;
  const asset = args?.assetId;
  cases.push({ name, wire: [encode(command), kindOf(media), encode(textOf(media)), kindOf(asset), encode(textOf(asset))].join('\t'),
    expected: String(result) });
}

const commands = ['theme-background', 'theme-read', 'Theme-background', 'theme-background ',
  'theme_background', 'theme-background\0', ''];
const medias = [undefined, null, false, 1, ['video'], {}, 'video', 'Video', 'VIDEO', 'video ', ''];
const otherMedias = medias.filter(value => value !== 'video');
const assets = [undefined, null, false, 1, '', ' ', 'asset-1', '한글🎞️', '\0', '\t\n', '\ufeff'];
for (const [c, command] of commands.entries()) {
  check(`cmd-${c}-missing-args`, command, undefined, 10_000);
  check(`cmd-${c}-null-args`, command, null, 10_000);
  for (const [m, media] of medias.entries()) {
    for (const [a, assetId] of assets.entries()) {
      const args = {};
      if (m !== 0) args.media = media;
      if (a !== 0) args.assetId = assetId;
      check(`cmd-${c}-media-${m}-asset-${a}`, command, args,
        c === 0 && m === 6 && a >= 5 ? 110_000 : 10_000);
    }
  }
}
let state = Number(seed) >>> 0;
function rand(n) {
  state = (Math.imul(1664525, state) + 1013904223) >>> 0;
  return (state >>> 8) % n;
}
const fixed = cases.length;
for (let i = 0; i < Number(count); i++) {
  const mode = i % 8;
  const nonce = rand(0x1000000).toString(16);
  const text = ['id-', '🌄', '한글-', '\0', ' '][rand(5)] + nonce;
  const command = mode === 4 ? commands[1 + rand(commands.length - 1)] : commands[0];
  const media = mode === 5 ? otherMedias[rand(otherMedias.length)] : 'video';
  const assetId = mode === 6 ? assets[rand(4)] : mode === 7 ? '' : text;
  check(`seeded-${i}`, command, { media, assetId }, mode < 4 ? 110_000 : 10_000);
}
console.error(`oracle: ${fixed} fixed + ${cases.length - fixed} seeded (seed ${seed}); hashes 2/2`);
for (const { name, count, first } of mutants) {
  if (!count) throw new Error(`Surviving mutant: ${name}`);
  console.error(`oracle/${name}: killed (${count} cases; first ${first})`);
}
process.stdout.write(JSON.stringify(cases));
