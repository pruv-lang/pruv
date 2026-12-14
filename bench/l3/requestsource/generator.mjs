// The registry is an input, including escaped spellings already registered by Lair.
const keys = ['abcdefgh', 'efghijkl', 'aaaaaaaa', '한글😀키값', 'ab"c\\def', 'ab\\"c\\\\def'];
const texts = [
  '', ' ', '\uFEFF\t\u00a0\u3000', '   first  \r\nsecond', '\n\n  first\rsecond \nlast',
  '줄 하나\n줄 둘', '문장. 그다음', '와!또? 다음', '끝。둘', '끝！둘', '끝？둘',
  'a.\u0085b', 'a.\uFEFFb', 'a!\u2028b', '🚲🤍? next', 'x'.repeat(119)+'😀x',
  'x'.repeat(118)+'😀x', '한'.repeat(120)+'끝', '🎲'.repeat(61), 'z'.repeat(100000),
  'abcdefghijkl', 'abcdefghabcdefgh', 'aa'.repeat(200), '한글😀키값 and abcdefgh',
  'ab"c\\def ab\\"c\\\\def', 'abcdefgh---efghijkl', 'x'.repeat(112)+'abcdefghijkl',
  'x'.repeat(110)+'abcdefghijkl!', 'a\0b', 'x.\r\n', 'a!.... b', '   \r \n  title   ',
  ...[9,10,11,12,13,32,160,5760,8192,8193,8194,8195,8196,8197,8198,8199,8200,8201,8202,8232,8233,8239,8287,12288,65279]
    .map(n => String.fromCharCode(n)+'a?'+String.fromCharCode(n)+'b'+String.fromCharCode(n))
];
const senders = [
  undefined, {via:'local'}, {via:'ai',sessionId:'s',sessionTitle:'부모'},
  {via:'ai',sessionId:'other'}, {via:'ai',sessionId:'s',sessionTitle:''},
  {via:'remote',deviceId:'pc'}, {via:'remote',deviceId:'pc',ai:{}},
  {via:'remote',deviceId:'pc',deviceName:'',ai:{sessionId:'',sessionTitle:'대화'}},
  {via:'remote',deviceId:'pc',deviceName:'컴퓨터',ai:{sessionTitle:'대화',sessionId:'s'}},
  {via:'remote',deviceId:'',deviceName:'',ai:{sessionTitle:'only'}},
  {via:'remote',deviceId:'',ai:{sessionTitle:''}}
];
const source = (id,title=id) => ({kind:'delegation-result',id,title,senderTitle:'worker',sessionId:'s'});
const message = {...source('child','요청'),kind:'session'};
const results = (...ids) => ({result:ids.map(id=>source(id))});
const both = {message,...results('a','b')};
const merged = [
  {id:'other',text:'x',createdAt:'1',attachmentIds:['lost'],requestSource:results('a')},
  {id:'old',text:'y',createdAt:'2',attachmentIds:['a','lost','b','a'],requestSource:both},
  {id:'third',text:'z',createdAt:'3'},
  {id:'fourth',text:'😀',createdAt:'4',attachmentIds:[]}
];
const delivery = {delegationIds:['b','a','a','z'],chars:3,text:'가😀',childIds:['c']};
const carried = {delegationIds:['a'],chars:1,text:'a'};
const first = {id:'new',delivery:carried,requestSource:both,merged};
const turns = [
  {id:'prev',requestSource:results('z')},
  {id:'origin',requestSource:{result:[source('a','first'),source('a','second'),source('miss')]}},
  {id:'origin',requestSource:results('a','b')},
  {id:'last',requestSource:{result:[source('b','last'),source('z')]}}
];
const recover = (origin,redeliver=delivery) => ({chain:{origin},redeliver});
const queue = ['pending','waiting','held'].flatMap(state => [
  {},{delivery:[]},{delivery:['d']},{delivery:['a'],attachments:[]},
  {delivery:['d'],attachments:[{id:'file'}]},{delivery:['d'],text:' '},{delivery:['d'],text:'request'}
].map((fields,i)=>({id:state+i,state,text:'',...fields})));

export function* cases() {
  // Vary insertion order and the borders of self-overlapping forms.
  for (const form of ['😀a😀a😀a', 'abababab', 'xxxyxxxy', 'aaabaaaa']) {
    const registry = [form, form+'xy', 'xy'+form, 'xyxyxyxy'];
    for (const text of [form.repeat(4), 'xy'+form+'xy', form+'xyxyxyxy'+form,
                        form+'xy'+form+'--'+form, 'X'+form.repeat(2)+'Y'+form+'Z']) {
      for (const keys of [registry,registry.slice().reverse()]) yield {op:'redact',text,keys};
    }
  }
  for (const text of texts) {
    for (const registry of [[],keys]) {
      for (const op of ['title','redact']) yield {op,text,keys:registry};
    }
    for (const from of senders) for (const title of [undefined,' \n ',text]) {
      yield {op:'incoming',session:{parent:{sessionId:'s'}},from,text,title,keys};
    }
  }
  for (const from of senders) for (const scheduled of [undefined,{...source('time'),kind:'schedule'}])
    yield {op:'incoming',session:{},from,text:'first. last',title:'  custom 😀\nnext',scheduled,keys};
  for (const requestSource of [undefined,{},both,{message},results(),results('a')])
    for (const parts of [undefined,[],merged,merged.slice(0,1),merged.slice(1)])
      for (const copyMessage of [false,true]) for (const copyResults of [false,true])
        for (const files of [undefined,{a:'new',b:''}])
          yield {op:'reproduce',turn:{id:'old',requestSource,merged:parts},options:{id:'new',copyMessage,copyResults},files,
            uuids:['u1','u2','u3']};
  for (const items of [undefined,[],queue,queue.slice().reverse()])
    for (const flags of [{},{fromQueue:[]},{fromQueue:queue},{originApproval:'ask'},
      {recovery:recover('prev')},{recovery:{chain:{origin:'prev'}}}])
      yield {op:'queue',session:{queue:items},spec:{id:'new',...flags}};
  const branches = [undefined,{id:'new'},first,{...first,id:'other'},{...first,delivery:undefined,merged:[]},
    {id:'new',delivery:carried},{id:'new',requestSource:{message}}];
  for (const branch of branches) for (const carried of [false,true]) yield {op:'clear',first:branch,carried};
  for (const turn of [{id:'new'},{id:'new',requestSource:both,merged,delivery}])
    yield {op:'apply',session:{turns:[]},turn,spec:{id:'new'},delivery:{included:[],text:'',childIds:[],sources:[]}};
  for (const branch of [undefined,{},...branches.map(first=>({first}))])
    for (const history of [[],turns]) for (const recovery of [undefined,{chain:{origin:'none'}},recover('origin'),
      recover('missing'),recover('prev',{delegationIds:['miss2'],chars:90}),recover('last',{delegationIds:[],chars:0})])
      for (const turn of [{id:'new'},{id:'new',requestSource:{...results('old'),message},delivery,merged:[]}])
        for (const d of [{included:[],text:'',childIds:[],sources:[]},{included:['a'],text:'😀',childIds:[],sources:[]},
          {included:['b','a'],text:'😀\n한글',childIds:['child'],sources:[source('a'),source('b')]}])
          yield {op:'apply',session:{branch,turns:history},turn,spec:{id:'new',recovery,merged},delivery:d};
}
