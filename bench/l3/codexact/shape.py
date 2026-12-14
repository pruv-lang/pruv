"""Compare each stream function to hand Rust after streams.py builds it.

Normalize qualified names, proof wrapper names and borrowed Vec/slice parameters.
Record explicit loop counts for review. Rust library loops, clone sites, moves,
in-place string growth and capacity choices still require source inspection.
"""
from pathlib import Path
import re
import sys

BASE = Path(__file__).resolve().parent.parent
LANES = {'codexact':'activity native commands tools media notices collab display',
         'claudeact':'activity commands files tools paths'}
# Single-expression helpers that are inline at the matching hand-Rust site.
INLINE = {
    ('codexact','activity'): {'take_head':'flush'},
    ('codexact','media'): {'has_time':'media_stream','emitted':'media_stream'},
    ('codexact','notices'): {'append':'String::push_str'},
    ('claudeact','activity'): {'title':'codexact::title','emitted':'activity_stream'},
    ('claudeact','files'): {'chosen_path':'settle','emitted':'files_stream'},
}


def normalize(signature):
    s = re.sub(r"'\w+\s*|::std::(?:\w+::)+|(?:root|display|core|codexact)::", '', signature)
    s = re.sub(r'pruv_[mp]_t_\d+_(?:\d+_\w+?_)*?\d+_([A-Z]\w*)', r'\1', s)
    s = re.sub(r'(?:mut\s+)?\w+\s*:(?!:)', '', s)
    s = re.sub(r'\s+', '', s).replace(',)', ')')
    return re.sub(r'&\[([^\]]+)\]',r'&Vec<\1>',s)


def functions(code):
    for m in re.finditer(r'^(?:pub )?fn (\w+)(?:<[^>]*>)?\s*(\([^{}]*?)\s*\{',code,re.M):
        yield m[1].replace('__pruv_body',''),normalize(m[2])


def loops(src, name):
    m = re.search(r'^(?:pub )?fn '+name+r'\b.*?(?=^(?:pub )?(?:fn|enum|struct) |\Z)',src,re.S|re.M)
    return len(re.findall(r'\b(?:for|while|loop)\b|\.iter\(\)\.any\(',re.sub('//[^\n]*','',m[0]))) if m else None


def compare(folder,lane):
    build = {'display':'tools','paths':'files'}.get(lane,lane)
    hand = (folder/(('tools' if lane=='display' else lane)+'.rs')).read_text()
    source = (folder/('display/root.pruv' if lane=='display' else lane+'.pruv')).read_text()
    generated = (folder/'work'/(build+'_rust.rs')).read_text()
    prefix = {'display':'pruv_p_f_2_7_display_', 'paths':'pruv_m_f_2_5_paths_'}.get(lane,'pruv_m_f_1_')
    h,g = dict(functions(hand)),dict(functions(generated))
    inline = INLINE.get((folder.name,lane),{})
    for name in re.findall(r'^(?:pub )?fn (\w+)',source,re.M):
        sig = g.get(prefix+str(len(name))+'_'+name, g.get(name))
        if sig is None:
            raise ValueError(f'{lane}.{name}: missing generated function')
        if name in inline:
            yield name, 'inline '+inline[name], None, loops(source,name)
        else:
            if h.get(name) != sig:
                raise ValueError(f'{lane}.{name}: hand {h.get(name)} vs generated {sig}')
            yield name,'match',loops(hand,name),loops(source,name)


if __name__=='__main__':
    for piece in sys.argv[1:] or LANES:
        for lane in LANES[piece].split():
            for row in compare(BASE/piece,lane):
                print(piece,lane,*row,sep='\t')
