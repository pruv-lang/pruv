import fs from 'node:fs';
import * as spec from './spec.mjs';

const [partsPath, seedArg, randomArg] = process.argv.slice(2);
const p = JSON.parse(fs.readFileSync(partsPath, 'utf8'));
const roles = ['Date','DateTime','InputTime','button','link','textbox','checkbox','radio',
  'combobox','menuitem','menuitemcheckbox','menuitemradio','tab','searchbox','slider',
  'spinbutton','switch','option','listbox','treeitem','PopUpButton','DisclosureTriangle',
  'ListBoxOption','generic','none','InlineTextBox','LineBreak','RootWebArea','StaticText',
  'paragraph','IFraMeLeaf','iframe','iframes','IFrame','Button','date',''];

const constants = p.roles;
const roleFacts = new Function('role', constants + `
  return [DATE_ROLES, INTERACTIVE_ROLES, SKIPPED_ROLES, TEXT_INPUT_ROLES].map(set => set.has(role));
`);
const nodeKey = new Function(p.nodeKey.replace('frame: FrameRef | undefined, node: number', 'frame, node')
  .replace('): string =>', ') =>') + '\nreturn nodeKey;')();
const treeOracle = new Function('nodes', 'scope', 'recorded', 'rootNode', 'inspected', constants + `
  const tab = {};
  const secretCaptureState = () => inspected.size !== 0;
  const send = async (_, {backendNodeId}) => ({node: {
    attributes: ['type', inspected.has(backendNodeId) ? 'password' : 'text']
  }});
  const sensitiveField = (_, type) => type === 'password';
  ${p.walk.replace(
    '(nodes: Params[], scope: Scope, startDepth: number, rootNode?: Params): Promise<boolean>',
    '(nodes, scope, startDepth, rootNode)'
  ).replace('new Map<string, Params>()','new Map()')
   .replace('new Set<Params>()','new Set()').replace('new Set<string>()','new Set()')
   .replace(': Promise<void>[] | undefined','').replaceAll(': Params','')
   .replace('new Map<string, string>()','new Map()')}
  return {protectedFields, containsField, refused: false};
  };
  return walkTree(nodes, scope, 0).then(async facts => ({
    ...facts,
    refused: rootNode ? await walkTree(nodes, scope, 0, rootNode) === true : false
  }));
`);

const normalize = s => String(s ?? '').replace(/\s+/g, ' ').trim();
const lineOracle = new Function('node', 'scope', 'protectedFields', 'containsField', 'shown',
  'draggable', 'auxUsed', 'editCandidate', 'specLine', constants + `
  const backendOf = node => node.backendDOMNodeId;
  const tab = {};
  const redactSecretText = (_, value) => value;
  ${p.oneLine.replace('(value: unknown, limit: number): string', '(value, limit)')}
  const format = specLine ?? oneLine;
  const AUX_LINE_LIMIT = 4;
  const depth = 0;
  for (const once of [0]) {
    ${p.lineHead.replaceAll(': Params','').replace('oneLine(node.name?.value, 120)', 'format(node.name?.value, 120)')}
    ${p.iframeIgnored}
    return ['Frame', name, ''];
    }
    ${p.lineDecision.replace(' as Params[] | undefined','')}
    ${p.value.replace('oneLine(node.value?.value, 120)', 'format(node.value?.value, 120)')}
    const choice = !SKIPPED_ROLES.has(role) ? 'Show' : editor ? 'Editor' : dragTarget ? 'Drag' : 'Focus';
    return [choice, name, value];
    }
    }
  }
  return ['Skip', '', ''];
`);

const hex = s => Buffer.from(s).toString('hex') || '-';
const bit = x => x ? '1' : '0';
const bits = values => values.map(bit).join('') || '-';
const emit = (kind, label, input, expected, kd = false, oracle = expected) =>
  console.log(JSON.stringify({kind,label,input,expected,kd,oracle}));

function line(label, overrides = {}) {
  const c = {role:'button', name:'label', value:'value', parentName:'', hidden:false, ancestor:false,
    sources:[], sameFrame:true, ignored:false, editor:false, drag:false, focus:false, budget:true, ...overrides};
  const node = {nodeId:'n', parentId:'p', frameId:c.sameFrame ? 'f' : 'other', backendDOMNodeId:1,
    role:{value:c.role}, name:{value:c.name, sources:c.sources}, value:{value:c.value}, ignored:c.ignored};
  const args = [node, {frameId:'f'}, new Set(c.hidden ? [node] : []), new Set(c.ancestor ? ['n'] : []),
    new Map([['p', c.parentName]]), new Set(c.drag ? [1] : []), c.budget ? 3 : 4,
    () => ({editor:c.editor, richtext:false, focusable:c.focus})];
  const oracle = lineOracle(...args);
  const wanted = lineOracle(...args, (value, limit) => spec.oneLine(String(value ?? ''), limit));
  const active = c.sources.filter(s => !s.superseded && s.value !== undefined);
  const input = ['L', hex(c.role), hex(normalize(c.name)), hex(normalize(c.value)), hex(c.parentName),
    ...[c.hidden,c.ancestor,c.name === c.value,active.some(s => s.attribute === 'value'),
      active.some(s => s.type === 'contents'),c.sameFrame,c.ignored,c.editor,c.drag,c.focus,c.budget].map(bit)];
  const pack = ([choice,name,value]) => [choice,hex(name),hex(value)].join(' ');
  emit('line',label,input.join(' '),pack(wanted),JSON.stringify(oracle) !== JSON.stringify(wanted),oracle);
}

async function tree(label, nodes, from = null, subframe = false) {
  const id = i => 'node-' + i;
  if (!spec.parentForest(nodes)) {
    emit('forest',label,['T',nodes.length,...nodes.map(n => n.parent ?? '-')].join(' '),'Invalid',true);
    return;
  }
  const ax = nodes.map((n, i) => ({
    nodeId:id(i), parentId:n.parent === null ? (n.missing ? 'missing' : undefined) : id(n.parent),
    backendDOMNodeId:i+1, role:{value:n.role ?? 'textbox'}, properties:[
      {name:'protected',value:{value:n.prop ?? false}},
      {name:'autocomplete',value:{value:n.auto ?? ''}}
    ]
  }));
  const recorded = new Set(nodes.flatMap((n,i) => n.recorded ? [i+1] : []));
  const inspected = new Set(nodes.flatMap((n,i) => n.inspected ? [i+1] : []));
  const facts = await treeOracle(ax, {session:subframe ? 'sub' : undefined}, recorded, ax[from], inspected);
  const fields = ax.map(n => facts.protectedFields.has(n));
  const flags = nodes.flatMap(n => [!subframe && n.recorded,n.prop === true,
    (n.auto ?? '').toLowerCase().split(/\s+/).includes('one-time-code'),
    n.inspected && (roleFacts(n.role ?? 'textbox')[3] || n.role === 'button')].map(bit));
  emit('fields',label,['P',nodes.length,...flags].join(' '),bits(fields));
  emit('ancestor',label,['A',nodes.length,...nodes.flatMap((n,i) => [n.parent ?? '-',bit(fields[i])])].join(' '),
    bits(ax.map(n => facts.containsField.has(n.nodeId))));
  if (from !== null) {
    emit('under',label,['U',nodes.length,...nodes.flatMap((n,i) => [n.parent ?? '-',bit(fields[i])]),from].join(' '),
      bit(facts.refused));
  }
}

for (const role of roles) {
  emit('roles',role,'R '+hex(role),bits(roleFacts(role)));
  line('role '+role,{role});
}
line('hidden button',{hidden:true});
line('hidden textbox retains label',{role:'textbox',hidden:true});
line('hidden equality',{role:'textbox',hidden:true,name:'value'});
line('active value source',{role:'textbox',hidden:true,sources:[{attribute:'value',value:{}}]});
line('protected descendant contents',{ancestor:true,sources:[{type:'contents',value:{}}]});
line('superseded contents',{ancestor:true,sources:[{type:'contents',value:{},superseded:true}]});
line('missing contents value',{ancestor:true,sources:[{type:'contents'}]});
line('drag beats aux budget',{role:'generic',drag:true,budget:false});
line('focus within budget',{role:'generic',focus:true});
line('focus past budget',{role:'generic',focus:true,budget:false});
line('editor beats drag',{role:'none',editor:true,drag:true});
line('wrong frame',{sameFrame:false});
line('ignored iframe',{role:'iframe',ignored:true});
line('static dedup',{role:'StaticText',name:'겹침',parentName:'앞 겹침 뒤'});
line('static absent',{role:'StaticText',name:'겹침',parentName:'앞 겹친 뒤'});
line('empty static',{role:'StaticText',name:''});
for (const n of [118,119,120,121]) {
  for (const tail of ['x','é','한','🧪','  \t\u00a0한 \n ']) {
    line('clip '+n+' '+JSON.stringify(tail),{name:'a'.repeat(n)+tail,value:'한'.repeat(n)+tail});
  }
}
await tree('empty',[]);
await tree('single field',[{parent:null,prop:true}],0);
await tree('missing parent',[{parent:null,missing:true,recorded:true}],0);
await tree('ancestor chain',[{parent:null},{parent:0,prop:true},{parent:1},{parent:2,auto:'off\tONE-TIME-CODE'}],2);
await tree('unrelated selector',[{parent:null},{parent:0,prop:true},{parent:0}],2);
await tree('subframe recorded ignored',[{parent:null,recorded:true},{parent:0,inspected:true,role:'button'}],1,true);
await tree('non-boolean protected',[{parent:null,prop:'true',auto:'x-one-time-code',role:'link',inspected:true}],0);
await tree('cycle',[{parent:1},{parent:0}],0);
await tree('self-cycle',[{parent:0}],0);

const frame = {frameId:'frame',frameDoc:3,targetGen:5,sessionId:'session'};
for (const [label,a,b,aId,bId] of [
  ['same top frame',undefined,undefined,11,11],
  ['distinct backend id',undefined,undefined,11,12],
  ['top and subframe',undefined,frame,11,11],
  ['same subframe',frame,{...frame},11,11],
  ['frame id',frame,{...frame,frameId:'other'},11,11],
  ['frame doc',frame,{...frame,frameDoc:4},11,11],
  ['target generation',frame,{...frame,targetGen:6},11,11],
  ['session',frame,{...frame,sessionId:'other'},11,11],
  ['absent session equals empty',{...frame,sessionId:undefined},{...frame,sessionId:''},11,11],
]) {
  const pack = (f,id) => [hex(f?.frameId ?? ''),hex(f?.sessionId ?? ''),f?.frameDoc ?? 0,f?.targetGen ?? 0,id];
  emit('key',label,['K',...pack(a,aId),...pack(b,bId)].join(' '),bit(nodeKey(a,aId) === nodeKey(b,bId)));
}

let state = Number(seedArg) >>> 0;
function rand(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % n;
}
const pick = xs => xs[rand(xs.length)];
const chance = () => rand(2) === 0;
const names = ['', 'value', 'label', ' 한\t글 ', '🧪'.repeat(75), 'ø'.repeat(119)+'🧪'];
for (let i = 0; i < Number(randomArg); i++) {
  line('random line '+i, {role:pick(roles),name:pick(names),value:pick(names),parentName:'x'+normalize(pick(names)).slice(0,100),
    hidden:chance(),ancestor:chance(),sameFrame:rand(8)>0,ignored:rand(8)===0,editor:chance(),drag:chance(),focus:chance(),
    budget:chance(),sources:[{type:pick(['contents','attribute']),attribute:pick(['value','title']),value:{},superseded:chance()}]});
  const nodes = Array.from({length:rand(24)+1}, (_, j) =>
    ({parent:j && rand(5) ? rand(j) : null,prop:rand(7)===0,recorded:rand(11)===0,auto:pick(['off','', 'off one-time-code', 'x-one-time-code']),
      inspected:rand(5)===0,role:pick(roles)}));
  await tree('random tree '+i,nodes,rand(nodes.length),chance());
}
