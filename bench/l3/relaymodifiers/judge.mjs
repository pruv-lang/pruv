import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const [sourcePath, seedText, countText] = process.argv.slice(2);
const source = readFileSync(sourcePath, 'utf8');
const seed = Number(seedText);
const count = Number(countText);

function instantiate(helperSource) {
  const code = stripTypeScriptTypes(helperSource);
  const window = { lair: { hostPlatform: '' } };
  const withLocalPlatform = new Function('window', 'MAC_KEYS', `${code}\nreturn modifiersOf;`);
  const classifiers = [withLocalPlatform(window, false), withLocalPlatform(window, true)];
  return (event, localMac, hostMac) => {
    window.lair.hostPlatform = hostMac ? 'darwin' : 'linux';
    return classifiers[Number(localMac)](event);
  };
}

function replaceOnce(old, replacement) {
  if (source.split(old).length !== 2) throw new Error(`Mutation site is not unique: ${old}`);
  return instantiate(source.replace(old, replacement));
}

function eventFromMask(mask, type) {
  return {
    type,
    shiftKey: Boolean(mask & 1),
    ctrlKey: Boolean(mask & 2),
    altKey: Boolean(mask & 4),
    metaKey: Boolean(mask & 8),
  };
}

const original = instantiate(source);
const cases = [];
function add(name, event, localMac, hostMac) {
  const { shiftKey, ctrlKey, altKey, metaKey } = event;
  const flags = [shiftKey, ctrlKey, altKey, metaKey, localMac, hostMac];
  cases.push({ name, event, localMac, hostMac, wire: flags.map(Number).join(''),
    expected: original(event, localMac, hostMac) });
}

for (let mask = 0; mask < 64; mask++) {
  add(`exhaustive/${mask}`, eventFromMask(mask, 'pointermove'), Boolean(mask & 32), Boolean(mask & 16));
}

let state = seed;
function next() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 0;
}

const calls = ['pointerdown', 'pointermove', 'pointermove', 'pointerup', 'space', 'key'];
let mask = 0;
let localMac = false;
for (let index = 0; index < count; index++) {
  const call = calls[index % calls.length];
  if (index % (calls.length * 64) === 0) localMac = Boolean(next() & 1);
  const draw = next();
  if (call === 'pointerdown' || (call === 'pointermove' && (draw & 7) === 0) || call === 'key') {
    const drawMask = (draw >>> 8) & 15;
    mask = ((draw >>> 12) & 3) === 0 ? drawMask : drawMask & ((draw >>> 16) & 15);
  }
  const event = eventFromMask(call === 'space' ? mask & 1 : mask,
    call === 'space' || call === 'key' ? 'keydown' : call);
  if (call === 'space') event.key = ' ';
  if (call === 'key') event.key = 'Enter';
  const hostMac = Boolean(index & 1);
  add(`stream/${index}/${call}`, event, localMac, hostMac);
}

const mutants = {
  equality: replaceOnce("MAC_KEYS !== (window.lair.hostPlatform === 'darwin')",
    "MAC_KEYS === (window.lair.hostPlatform === 'darwin')"),
  unconditional_swap: replaceOnce("MAC_KEYS !== (window.lair.hostPlatform === 'darwin')", 'true'),
  post_mapping_sort: replaceOnce('return list;', 'return list.sort();'),
};
const kills = {};
for (const [name, mutant] of Object.entries(mutants)) {
  const first = cases.find(({ event, localMac, hostMac, expected }) =>
    JSON.stringify(mutant(event, localMac, hostMac)) !== JSON.stringify(expected));
  if (first === undefined) throw new Error(`Surviving mutant: ${name}`);
  kills[name] = first.name;
}

process.stdout.write(JSON.stringify({
  cases: cases.map(({ name, wire, expected }) => ({ name, wire, expected })),
  kills,
}));
