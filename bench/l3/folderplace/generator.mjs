// Synthetic snapshots only. The pre-broad FolderPlace (d0835c57e) omitted broad.
const project = {
    id: 'project 한글🦊', name: '작업 폴더', path: '/projects/nested',
    folders: [{path: '/attachments'}], defaultFolderId: 'f1', groupId: 'g1',
    createdAt: '2026-01-04T03:02:01.000Z', autoCompactTokens: 0,
    rolePolicy: {preset: 'custom', roles: {review: {use: 'main'}}, rules: {reviewRounds: 1}},
    rolePolicyRevision: 'rev2', rolePolicyState: 'retired',
};
const old = {id: 'older', name: 'Old', path: '/projects', createdAt: project.createdAt};
const owners = [undefined, {path: '/projects'}, {path: '/projects', id: ''}, {path: '/projects', id: 'parent'}];
const flags = [{}, {trust: false}, {trust: true}, {trust: false, broad: false},
    {broad: true}, {trust: false, broad: true}, {trust: true, broad: true}];
const verify = {code: 'verify-failed', message: '확인 실패 🐾\nline two'};
const errors = [undefined, verify, {message: ''},
    {message: 'fallback', key: 'unknown.key', args: {some: '값'}},
    {message: 'no argument', key: 'wireWork.folder.project.missing'},
    {message: 'localized', key: 'wireWork.folder.trustRequired'},
    {message: 'wire', key: 'wireWork.folder.project.other', args: {path: 'foo {code}', code: ', EIO'}}];
const stat = canonical => ({canonical, errno: '', directory: true, linked: false, link_errno: '', secret: false});
function sample(platform, path, options = {}) {
    const win = platform === 0;
    const root = win ? 'C:\\Work' : '/work';
    const target = {...stat(path), ...options.target};
    return {
        platform, root, home: win ? 'C:\\Users\\me' : '/home/me',
        systems: win ? ['C:\\Windows', 'C:\\Program Files'] : ['/usr', '/System', '/tmp', '/dev', '/opt'],
        data: win ? 'C:\\App\\data' : '/app/data', name: '새 폴더 🚀',
        place: {path}, created: path, owner: undefined, project,
        ...options, target, inherited: {...target, ...options.inherited},
        workspace: {...stat(Object.hasOwn(options, 'root') ? options.root ?? '' : root), ...options.workspace},
    };
}
function* choices(platform, path, options = {}) {
    for (const fields of flags) {
        const place = {path, ...fields};
        yield sample(platform, path, {...options, direct: true, place});
        for (const owner of owners) {
            for (const [p, err] of [[undefined, undefined], [project, undefined], [old, verify]]) {
                yield sample(platform, path, {...options, owner, place, project: p, verifyError: err});
            }
        }
    }
    for (const verifyError of errors) {
        yield sample(platform, path, {...options, place: 'new', verifyError});
    }
}
export function* cases() {
    for (const platform of [2, 1]) {
        for (const path of ['/work/한 글🦊', '/work', '/workspace', '/work/nested/project', '/projects/nested/kid',
            '/home/me', '/home', '/', '/usr/bin', '/System/Library', '/tmp', '/dev', '/proc/self', '/run', '/sys',
            '/app/data', '/app/data/files', '/app', '/app/database', '/Volumes', '/Volumes/외장', '/Volumes/disk/user',
            '', 'relative', '/Work/team', '/work/a\tb\nc', '/work/{path} $&']) {
            yield* choices(platform, path);
        }
    }
    for (const path of ['C:\\Work\\ABC', 'c:/Work/foo', 'C:\\WORKSHOP', 'D:\\', 'C:\\Users', 'C:\\Users\\me',
        'c:\\windows\\Sys', 'C:\\Program Files', 'C:\\App', 'C:\\App\\DATA\\x', 'D:relative', 'C:\\Work\\공백 😺',
        '\\\\srv\\share', '\\\\srv\\share\\팀', '\\\\?\\UNC\\srv\\share\\팀', '\\\\?\\C:\\Work\\child',
        '\\\\?\\D:\\', '\\\\.\\Device\\disk']) {
        yield* choices(0, path, path === 'c:/Work/foo' ? {target: {canonical: 'C:\\Work\\foo'}} : {});
    }
    yield* choices(0, '\\\\?\\UNC\\srv\\share\\Root\\child', {root: '\\\\srv\\share\\Root'});
    for (const root of [null, undefined, '', 'work', '/', '/home', '/home/me']) {
        yield* choices(2, '/projects/kid', {root});
    }
    for (const patch of [{linked: true}, {canonical: '/moved'}, {canonical: '/WORK'}, {directory: false},
        ...['ENOENT','ENOTDIR','EPERM','EACCES','EIO','ETIMEDOUT'].flatMap(e => [{errno:e}, {link_errno:e}])]) {
        yield* choices(2, '/outside', {workspace: patch});
        yield* choices(2, '/work/x', {target: patch});
        yield* choices(2, '/projects/x', {target: patch});
    }
    yield* choices(2, '/work/x', {target: {canonical: '/work/X'}});
    yield* choices(2, '/work/x', {target: {secret: true}});
    yield* choices(2, '/work/data', {data: '/work/data'});
    yield* choices(2, '/secret', {target: {secret: true}});
    yield* choices(2, '/usr/tool', {workspace: {errno: 'ENOENT'}});
    for (const inherited of [{errno: 'EIO'}, {directory: false}, {canonical: '/app/data/x'},
        {canonical: '/proc'}, {canonical: '/usr/other'}]) {
        yield* choices(2, '/usr/tool', {inherited});
    }
    const lookupError = {key:'wireRequests.service.projectLimit', args:{max:100},
        message:'프로젝트는 100개까지 등록할 수 있어. 안 쓰는 프로젝트를 해제해 줘.'};
    for (const path of ['/outside', '/usr/tool']) {
        for (const owner of owners) {
            for (const outsideError of [undefined, {message:'lookup failed',code:'EIO'}]) {
                yield sample(2, path, {owner, outsideError, lookupError, verifyError: verify});
            }
        }
        yield sample(2, path, {place:{path,trust:true,broad:true}, lookupError, verifyError:verify});
    }
    // Exercise both localized reasons and absent-argument fallback on callback errors.
    for (const key of [
        'wireWork.workspace.noneChosen',
        'wireWork.folder.project.missing',
        'wireWork.folder.project.notDir',
        'wireWork.folder.project.denied',
        'wireWork.folder.project.other',
        'wireWork.folder.project.dataFolder',
        'wireWork.folder.project.pseudo',
        'wireWork.folder.broadConsent',
        'wireWork.folder.rootFix.missing',
        'wireWork.folder.rootFix.denied',
        'wireWork.folder.rootFix.other',
        'wireWork.folder.absoluteRequired',
        'wireWork.folder.homeNotAllowed',
        'wireWork.folder.rootChanged',
        'wireWork.folder.rootCaseMismatch',
        'wireWork.folder.generic.missing',
        'wireWork.folder.generic.notDir',
        'wireWork.folder.generic.denied',
        'wireWork.folder.generic.other',
        'wireWork.folder.trustRequired',
        'wireRequests.folder.moved',
        'wireRequests.folder.caseOnly',
        'wireRequests.folder.outside',
    ]) {
        for (const args of [{}, {path:'/한 글🦊', root:'/apps', canonical:'/moved', code:', EIO', reason:'이유', reasonEn:'why'}]) {
            yield sample(2, '/work/new', {place:'new', verifyError: {key, message:'fallback', args}});
        }
    }
    for (const name of ['', '  ', '새 이름 👩‍🚀', 'a\nb\tc', '한🌞'.repeat(4096)]) {
        for (const createError of errors) {
            yield sample(2, '/work/'+name, {name, place:'new', createError, verifyError:verify});
        }
        yield sample(2, '/projects/'+name, {name, owner: owners[3], project: {...project, id: name}});
    }
}
