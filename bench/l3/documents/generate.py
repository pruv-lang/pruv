"""Deterministic fixtures. No production records or filesystem input."""
import io
import zipfile


def zip_cases():
    for method in (zipfile.ZIP_STORED, zipfile.ZIP_DEFLATED):
        stream = io.BytesIO()
        with zipfile.ZipFile(stream, 'w', compression=method) as z:
            for name in ('../escape', '/root', 'a\\b', '한글😅', './dir/'):
                item = zipfile.ZipInfo(name)
                item.compress_type = method
                item.extra = b'\x01\x00\x00\x00'
                item.comment = b'comment'
                z.writestr(item, name.encode() * 32)
        data = stream.getvalue()
        yield dict(hex=data.hex())
        start = data.index(b'PK\x01\x02')
        for at, n, value in [(start, 4, 0), (start+24, 4, -1), (start+28, 2, -1),
                             (-12, 2, -1), (-6, 4, -1), (-6, 4, len(data)-45),
                             (-12, 2, 6), (start+24, 4, -2), (0, 4, 0)]:
            b = bytearray(data)
            b[at:at+n] = (value % (1 << (8*n))).to_bytes(n, 'little')
            yield dict(hex=b.hex())
        for i in (1, 21, 22, 50, 65535, 65536):
            yield dict(hex=(data + b'x' * i).hex())
    for b in (b'', b'PK', b'PK\x05\x06' + bytes(18), bytes(21), bytes(70000)):
        yield dict(hex=b.hex())
    yield dict(hex=(bytes(1000000)).hex(), big=True)


def ks_table():
    # Build-time repertoire, not a decoder. Node ICU uses the older KS grid
    # with two user-defined rows and without the 1998 additions.
    out = bytearray()
    for row in range(161, 255):
        for col in range(161, 255):
            cp = ord(bytes((row, col)).decode('cp949', 'replace')[0])
            if row in (201, 254):
                cp = 0xe000 + (row == 254)*94 + col-161
            elif row == 162 and col in (230, 231):
                cp = 65533
            out.extend(cp.to_bytes(2, 'little'))
    return bytes(out)


def decode_cases():
    import random
    rng = random.Random(103)
    for s in ('', 'plain', '가나다😄\r\n', '\ufeff\ufeffX', 'x\x00y'):
        for codec in ('utf8','utf-8-sig','utf-16le','utf-16be'):
            b = dict([('utf-16le',b'\xff\xfe'), ('utf-16be',b'\xfe\xff')]).get(codec,b'')
            yield dict(hex=(b+s.encode(codec)).hex())
    for h in ('b0a1b3aa','8141','ff','fe','efbb','efbbbf80','efbbbfeda080','fffe00d800',
              'fffe00dc','feffd8010041','fffe01','fffe00d800d8','fefffeff','c9a1fea1','a2e6a2e7'):
        yield dict(hex=h)
    for n in (8191, 8192):
        yield dict(hex=(b'A'*n+b'\0').hex())
    for i in range(128,256):
        yield dict(hex=(b'\xff'+b''.join(bytes([i,j,32]) for j in range(256))).hex())
    for i in range(40):
        for bom in ('', 'fffe', 'feff', 'efbbbf'):
            yield dict(hex=bom+rng.randbytes(i*3).hex())
    for enc in ('utf-8','utf-16','cp949'):
        yield dict(hex=('한글 line. '*30000).encode(enc).hex(),big=True)


def chunker_cases():
    import random
    rng = random.Random(730)
    samples = ['', '  ', 'a\nb\nc', '# 제목\n\n```rs\nfn test() {}\n```',
               '\ufeff\u00a0◀\u3000abc\u0085', '😄🙂abcd😀', 'abcd \n 123 xyz',
               'one\r\ntwo\r\n😀.', 'a  b    c\n\n\n', '漢字' * 40]
    for n in range(2, 24):
        for lines in (samples, [], ['', 'a', 'b', '', '  ', 'c'],
                      [''.join(rng.choices('abcd \t\n가😀\u3000\ufeff\u0085', k=rng.randrange(50))) for _ in range(15)]):
            yield dict(limit=n, lines=lines, ocr=n%2 == 0)
    yield dict(limit=1500, lines=samples*800, ocr=True, big=True)


def search_cases():
    import random
    rng = random.Random(912)
    words = ['한국어검색', '한글', 'A.B', '영어ABC123', '𠀀漢文', 'ひらカナ', '東京',
             '一二三四五六七八九十', 'İΣ', 'AΣ', 'a\u0301', '١٢٣', '29', '0', '2',
             '001', '4294967294', '4294967295', '𠀀𠀁', '𠀀𠀁𠀂', '😄', '']
    for i, q in enumerate(words):
        for texts in ([], [''], words, [q, q+' '+q, q.upper(), ' ', q+q]):
            yield dict(texts=texts, query=q+' '+q, legacy='"'+q+'"')
    for key in ('𠀀漢文', r'\ud840\udc00漢文', '漢𠀀文'):
        yield dict(texts=['𠀀漢文'],query='𠀀漢',legacy='{"'+key+'":[0,1]}')
    for i in range(55):
        yield dict(texts=[' '.join(rng.choices(words,k=rng.randrange(1,40))) for _ in range(i)],
                   query=' '.join(rng.choices(words,k=7)), legacy='{"𠀀AB":1}')
    yield dict(texts=[' '.join(words)*3]*1200, query='𠀀漢文 한국어검색 29', legacy='"𠀀"', big=True)


def png_cases():
    import random
    rng = random.Random(901)
    for w,h,k in [(0,2,1), (-1,4,1), (10,0,2), (1,1,4), (10,3,3)]:
        yield dict(w=w,h=h,k=k,cap=10,hex='')
    for k in (1,2,3):
        for w,h in [(1,1),(2,1),(7,3),(8,1),(9,17),(23,35),(257,1),(21845,2),(512,480)]:
            n = h*((w+7)//8 if k == 1 else w*(k+1))
            for cap in (1, 16, w*h, w*h+1):
                yield dict(w=w,h=h,k=k,cap=cap,hex=rng.randbytes(n).hex(),big=w==512 and cap==w*h)
    for h in ('00', 'ff', '55','01'):
        yield dict(w=8,h=1,k=1,cap=8,hex=h)
    yield dict(w=4,h=1,k=3,cap=4,hex='00000000ff0102ff0102037f12345680')
    for k in (1,2,3):
        for size in (0,1,3,4,7):
            yield dict(w=11,h=4,k=k,cap=44,hex=rng.randbytes(size).hex())


def archive_cases():
    import json
    version = 'a'*64
    sheet = '한글\t"\\\r\b\f\n\x00\x1f😀'
    locations = [dict(kind='page', page=7), dict(kind='lines', **{'from':2,'to':7}),
                 dict(kind='cells', sheet=sheet, range='A1:D2', row1=1,row2=2,col1=1,col2=4),
                 dict(kind='block', **{'from':5,'to':8}), dict(kind='image')]
    chunks = [dict(loc=loc,text=t) for loc,t in zip(locations, ['𠀀漢文','😄\n가나다','한\t글','', 'OCR'])]
    chunks[0]['ocr'] = dict(confidence=56.5,blurry=True)
    chunks[4]['ocr'] = dict(confidence=98.5,blurry=False)
    blocks = [dict(n=n+1,kind=k,chars=n*2) for n,k in enumerate(['p','h','li','tr'])]
    msg = dict(key='wireDocs.error.jobTimeout',args=dict(sheet=sheet,number=2))
    status = dict(kind='pdf',state='partial',sourceVersion='b'*64,version=version,
                  ref=dict(version=version,root='temp'),chunkCount=5,charCount=16,locKind='page',
                  missing=['p3','p4'],notes=['note'],missingI18n=[msg,None],notesI18n=[msg],
                  reason='test',reasonI18n=msg,pages=7,blocks=4,lines=5,
                  sheets=[dict(name=sheet,rows=2,cols=4)],ocr=dict(units=2,confidence=77.3,blurry=1),size=500)
    old = dict(kind='text',state='done',missing=[],notes=[])
    for count in (0,1,5,2500):
        rows = (chunks*(count//5+1))[:count]
        index = json.dumps(dict(v=1,count=count,avg=1,lens=[1]*count,
                                terms={'𠀀漢文':[0,1]} if count else {}),ensure_ascii=False,separators=(',',':'))
        for mode in ('current','legacy','sparse','invalid','missing'):
            if count == 2500 and mode!='current':
                continue
            for first,last in ([(1,3)] if count==2500 else [(1,5),(2,4),(4,4),(7,9),(3,2)]):
                data = dict(version=version,extractor='rev2;synthetic',status=status if mode=='current' else old,
                            chunks=rows,index=index)
                if mode in ('current','legacy'):
                    data.update(blocks=blocks,previewHtml='<p>🐈</p>' if mode=='current' else '')
                data['status'] = dict(data['status'],chunkCount=count,charCount=sum(len(r['text'].encode('utf-16le'))//2 for r in rows))
                yield dict(op='doc',now=1800000000000,mode=mode,replacing=first==2,data=data,first=first,last=last,big=count==2500,
                           metadata=dict(v=2 if mode=='invalid' else 1,status=mode!='missing',current=mode!='legacy'))
    now = 1800000000000
    entries = []
    for i,name in enumerate(['.tmp-stale','.old-stale','.tmp-live','.other','1'*64,'2'*64,'3'*64,'4'*64,
                             '5'*64,'6'*64,'7'*64,'8'*64,'A'*64,'0'*63,'dir']):
        entries.append(dict(name=name,is_dir=i!=11,mtime=now-(3600000 if i in (2,10) else 7200000-i*1000),
                            v=2 if i==9 else 1,status=i!=10,bytes=100+i))
    for limit in (0,100,230,330,440,550,10000):
        for pinned in ([],['1'*64,'4'*64]):
            yield dict(op='evict',entries=entries,now=now,limit=limit,pinned=pinned,keep='2'*64)
    yield dict(op='evict',entries=entries,now=now,limit=0,pinned=[e['name'] for e in entries],keep='')
    # Sub-millisecond ordering reverses name order. A large entry must not be clamped.
    precise = [dict(entries[4],mtime=now-0.25,bytes=2**40+5),
               dict(entries[6],mtime=now-0.75,bytes=1)]
    for limit in (2**40+5,2**40+1):
        yield dict(op='evict',entries=precise,now=now,limit=limit,pinned=[],keep='')
    for root in ('/root','/root/','/','/문서',''):
        yield dict(op='roots',root=root,paths=[root,root+'2',root+'/a',root+'/',root+'/서브/file','/other',''])
    for n in (0,1,4,5,8,9,12):
        reads = []
        for i in range(n):
            if i in (4,8):
                reads.append((0,1))
            reads.append((i,1))
        if n:
            reads.extend([(0,1), (0,2), (0,2)])
        yield dict(op='cache',n=n,reads=reads)
