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
