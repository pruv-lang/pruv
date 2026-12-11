import { readFileSync } from 'node:fs';

const original = readFileSync(process.argv[2], 'utf8');
const mutations = {
  original,
  unconditional: original.replace('if (list.children[index] !== el) ', ''),
  snapshot: 'const old = [...list.children];\n' +
    original.replace('list.children[index] !== el', 'old[index] !== el'),
  closeEach: original.replace(/^.*closeContextMenuIn.*\n/m, '')
    .replace('list.lastElementChild?.remove();', '{ closeContextMenuIn(list); list.lastElementChild?.remove(); }'),
  trimFront: original.replace('list.lastElementChild', 'list.children[0]'),
  wrongHidden: original.replace('!next.length', 'Boolean(next.length)'),
};

function run(source, payload) {
  const reconcile = new Function('list', 'next', 'closeContextMenuIn', source);
  const nodes = Array.from({ length: 32 }, (_, id) => ({ id }));
  const ids = (field) => field ? field.split(' ').map((id) => nodes[Number(id)]) : [];
  const label = (node) => node?.id ?? '-';
  return payload.map((line) => {
    const [old, focused, initiallyHidden, desired] = line.split('|');
    const children = ids(old);
    let focus = focused === '-' ? null : nodes[Number(focused)];
    let hidden = initiallyHidden === '1';
    const effects = [];
    for (const node of nodes) {
      node.remove = () => {
        effects.push('R' + node.id);
        children.splice(children.indexOf(node), 1);
        if (focus === node) focus = null;
      };
    }
    const list = {
      children,
      get lastElementChild() { return children.at(-1); },
      set hidden(value) { hidden = value; effects.push('H' + Number(value)); },
      insertBefore(node, anchor) {
        effects.push('M' + node.id + ' >' + label(anchor));
        if (node === anchor) return;
        const from = children.indexOf(node);
        if (from >= 0) {
          children.splice(from, 1);
          if (focus === node) focus = null;
        }
        children.splice(anchor === null ? children.length : children.indexOf(anchor), 0, node);
      },
    };
    reconcile(list, ids(desired), (target) => {
      if (target !== list) throw new Error('wrong menu target');
      effects.push('C');
    });
    return [
      children.map((node) => node.id).join(' '), label(focus), Number(hidden), effects.join(';'),
    ].join('|');
  });
}

const payload = readFileSync(0, 'utf8').trimEnd().split('\n');
const variant = process.argv[3] ?? 'original';
if (!Object.hasOwn(mutations, variant) || (variant !== 'original' && mutations[variant] === original)) {
  throw new Error('mutation did not change pinned statements: ' + variant);
}
process.stdout.write(run(mutations[variant], payload).join('\n') + '\n');
