import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync, openSync, writeFileSync, closeSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {cases} from './generator.mjs';

function read(path, hash) {
  const text = readFileSync(process.argv[2] + '/src/' + path + '.ts', 'utf8');
  assert.equal(createHash('sha256').update(text).digest('hex'), hash);
  return stripTypeScriptTypes(text);
}
const url = code => 'data:text/javascript;base64,' + Buffer.from(code).toString('base64');
const common = read('shared/common-memory', 'c9724c7f59c4bf9b67234ab4e3816fc8cbd3591b159e44c62052201aaa9e4fda');
const limits = read('shared/requests/migrate', '0826e943bbb7d274619a070405d133cc36b7f9c5b4bb153922767100de807b06');
const code = read('backend/migrate/memory-split', 'a7b1e423696396c45d65bde881fb0819994469a960a5617d35e34ac8ee2cea2f');
const {splitMemoryText} = await import(url(code.replace('../../shared/common-memory', url(common))
  .replace('../../shared/requests/migrate', url(limits))));

const hex = s => Buffer.from(s).toString('hex');
const inputs = openSync('work/inputs', 'w');
const outputs = openSync('work/oracle', 'w');
let count = 0, full = false;
for (const [input, tag = '-'] of cases()) {
  const r = splitMemoryText(input);
  const row = [r.dropped, r.more, r.items.length];
  for (const item of r.items) {
    assert.equal(typeof item.text, 'string');
    assert.ok(item.section === undefined || item.section.length > 0);
    assert.ok(item.noise === undefined || item.noise === true);
    row.push('s' + hex(item.text), item.section === undefined ? '-' : 's' + hex(item.section), !!item.noise);
    if (item.section && item.noise && r.more && r.dropped) full = true;
  }
  writeFileSync(inputs, tag + ' ' + hex(input) + '\n');
  writeFileSync(outputs, row.join(' ') + '\n');
  count++;
}
assert.ok(full);
closeSync(inputs);
closeSync(outputs);
console.log(count, createHash('sha256').update(readFileSync('work/oracle')).digest('hex'));
