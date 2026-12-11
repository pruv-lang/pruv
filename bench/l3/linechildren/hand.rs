use std::ptr;

/// The renderer owns the children and their identities.
pub(crate) trait Children<'node> {
    type Node: 'node;

    fn child(&self, index: usize) -> Option<&'node Self::Node>;
    fn insert_at(&mut self, index: usize, node: &'node Self::Node);
    fn len(&self) -> usize;
    fn remove_last(&mut self);
    fn close_context_menu(&mut self);
    fn set_hidden(&mut self, hidden: bool);
}

pub(crate) fn reconcile<'node, C: Children<'node>>(
    list: &mut C,
    desired: &[&'node C::Node],
) {
    for (index, &node) in desired.iter().enumerate() {
        if !list.child(index).is_some_and(|current| ptr::eq(current, node)) {
            list.insert_at(index, node);
        }
    }

    if list.len() > desired.len() {
        list.close_context_menu();
    }
    while list.len() > desired.len() {
        list.remove_last();
    }
    list.set_hidden(desired.is_empty());
}
