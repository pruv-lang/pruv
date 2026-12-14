// Only the projected fields of EngineInfo travel over the test boundary.
export function* cases() {
    const keyed = {kind:'custom', baseUrl:'https://example.invalid', auth:'bearer',
        api:'responses', models:['example'], needsKey:true};
    const branches = [
        {provider:keyed, invalid:true, blocked:true, translated:true, server:true},
        {provider:keyed, invalid:true, blocked:true},
        {provider:keyed, invalid:true, server:true},
        {provider:keyed, server:true},
        {provider:keyed},
        {provider:keyed, received:true},
        {provider:keyed, received:true, hasKey:true},
        {provider:{...keyed, needsKey:false}, received:true},
        {provider:{...keyed, needsKey:false}},
        {server:true}, {}, {missing:true}
    ];
    const roots = [{via:'local', scheduled:true, remoteRun:true}, {via:'local', scheduled:false},
        {via:'local'}, {via:'remote', deviceId:'remote', deviceName:'outer', ai:{sessionTitle:'t', sessionId:'s'}}];
    const senders = [undefined, ...roots, ...[...roots, {via:'ai', sessionId:'inner', turnId:'ignored',
        root:roots[0]}].map(root => ({via:'ai', sessionId:'세션🧪', turnId:'turn\n1', sessionTitle:'name',
            chainId:'chain', chainCount:2, root, senderApproval:'auto'}))];
    for (const name of ['계정🙂e\u0301', '', 'a\0b\n"\\', '긴'.repeat(2048)]) {
        for (const b of branches) for (const credit of [true, false, undefined]) {
            const engine = credit === false ? 'claude' : 'codex';
            const id = 'state/계정';
            const account = b.missing ? undefined : {
                id:'auth/계정', engine, name, createdAt:'2026-01-01T00:00:00Z',
                ...(b.invalid && {providerInvalid:true}), ...(b.provider && {provider:b.provider}),
                ...(credit !== undefined && {creditUse:credit})
            };
            const auth = {blocked:!!b.blocked, message:name, received:!!b.received, hasKey:!!b.hasKey,
                error:b.translated ? {key:'wireEngine.account.authExit', args:{name}} : undefined};
            const info = {state:'ready', available:true, detail:'정보', minimumVersion:'1.0'};
            const answer = b.missing ? undefined : {engine, name:'result', info,
                ...(credit !== undefined && {creditUse:credit}),
                ...(b.invalid && {blocked:'', blockedI18n:{key:'fixture', args:{name:'🧪', count:-2.5}}})};
            const other = {engine:'claude', name:'other', info:{...info,state:'checking',available:false}};
            const queries = [[id,answer],['',undefined],[id,other],['另',other],['',other],['另',undefined]];
            const list = [{info,creditUse:true,metered:false,preferred:true,unusable:false}];
            if (!b.missing) list.push({account:'另', name:'unchanged', info:other.info,
                creditUse:false, metered:true, preferred:false}, {account:'', info, creditUse:true,
                metered:false, preferred:false, unusable:true});
            if (b.invalid) list[0].name = 'replace me';
            for (const sender of senders) for (const fromSchedule of [false,true]) {
                if (name.length > 1000 && (sender !== senders.at(-1) || !fromSchedule)) continue;
                yield {id,account,auth,server:!!b.server,info,queries,engine,list,login:name,sender,fromSchedule};
            }
        }
    }
}
