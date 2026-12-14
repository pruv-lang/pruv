import {readFileSync, openSync, writeSync, closeSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import assert from 'node:assert/strict';
import {cases, keys} from './generator.mjs';

const read = path => readFileSync(process.argv[2]+'/src/'+path+'.ts', 'utf8');
const url = ts => 'data:text/javascript;base64,'+Buffer.from(stripTypeScriptTypes(ts)).toString('base64');
let current, events;
globalThis.boundary = {
    randomUUID: () => current.id,
    logLine: () => {
        events.push('L');
        if (current.logThrows) throw Error('log');
    },
};
const source = read('backend/automation/effect-gate')
    .replace("import { randomUUID } from 'node:crypto';", 'const {randomUUID} = globalThis.boundary;')
    .replace("import { logLine } from '../app-log';", 'const {logLine} = globalThis.boundary;')
    .replace('../../shared/automation-ops', url(read('shared/automation-ops')));
const {prepareEffect, createEffectGate, createEffectIntent} = await import(url(source));
const str = s => s === undefined ? '-' : 's'+Buffer.from(s).toString('hex');
const actor = a => a.kind === 'person' ? ['person',a.via,str(a.device)] :
    a.kind === 'ai' ? ['ai',str(a.sessionId),str(a.engine),str(a.turnId)] : ['task',str(a.scheduleId),str(a.runId)];
function item(x) {
    if (typeof x === 'boolean') return x ? 'b1' : 'b0';
    if (typeof x === 'number') {
        const buf = Buffer.alloc(8);
        buf.writeDoubleBE(x);
        return 'n'+buf.toString('hex');
    }
    return typeof x === 'string' ? str(x) : '-';
}
function row(tag, r) {
    assert(Object.keys(r.detail).every(k => keys.includes(k)));
    events.push(tag, str(r.id), str(r.at), ...actor(r.actor), 'a'+Buffer.from(r.action, 'utf16le').toString('hex'),
        str(r.target), r.result, str(r.effectKey), ...keys.map(k => item(r.detail[k])));
}
function append(r) {
    row('A', r);
    if (current.append === 'throw') throw Error('append');
    return current.append === 'ok';
}
let failUpdate;
function update(id, result, label) {
    events.push('U',str(id),result,str(label));
    if (failUpdate) throw Error('update');
}
const now = () => current.now;
const inputs = openSync('work/inputs','w'), oracle = openSync('work/oracle','w');
let serial = 0, count = 0;
const totals = {P:0, A:0, U:0, L:0};
for (const steps of cases()) {
    const record = createEffectGate(append, now);
    const begin = createEffectIntent(append, update, now);
    const input = [];
    events = [];
    for (const step of steps) {
        current = step;
        const id = step.id = '12345678-1234-4000-8000-'+String(++serial).padStart(12,'0');
        const {op, effect:e, append:answer, settles} = step;
        input.push(op, str(id), step.now, answer, ...actor(e.actor), str(e.action), str(e.target), e.result, str(e.effectKey),
            ...keys.map(k => item(e.args?.[k])), settles.length);
        if (op === 'prepare') row('P',prepareEffect(e,now()));
        else if (op === 'gate') record(e);
        else {
            const finish = begin(e);
            for (const {result,label,throws} of settles) {
                input.push(result,str(label),+throws);
                failUpdate = throws;
                finish(result,label);
            }
        }
    }
    for (const event of events) if (Object.hasOwn(totals,event)) totals[event]++;
    writeSync(inputs,input.join(' ')+'\n');
    writeSync(oracle,events.join(' ')+'\n');
    count++;
}
closeSync(inputs);
closeSync(oracle);
console.log({count,serial,...totals});
