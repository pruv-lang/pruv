export function oneLine(text, limit) {
  const clipped = text.replace(/\s+/g, ' ').trim().slice(0, limit);
  return clipped.replace(/[\uD800-\uDBFF]$/, '');
}

export function parentForest(nodes) {
  // Generated packets are already indexed in topological order.
  return nodes.every((node, i) => node.parent === null ||
    (Number.isInteger(node.parent) && node.parent >= 0 && node.parent < i));
}
