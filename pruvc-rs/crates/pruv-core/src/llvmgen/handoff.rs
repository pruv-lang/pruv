//! Keeps the host entry's handoff records (owned_handoff.ll) on the current block while it moves.
//! A record lets go of the old address before the allocator can give that address to another `par`
//! branch: `take` before the call that may free the block, `put` the new one after it.
use super::*;

impl FnGen<'_> {
    /// `pruv_node_realloc_v1` of a byte-counted block; `tracked` if it may be a handed-off one.
    pub(super) fn node_realloc(
        &mut self,
        tracked: bool,
        data: &str,
        old: &str,
        new: &str,
        align: &str,
    ) -> R<String> {
        let record = tracked.then(|| self.handoff_take(data)).transpose()?;
        let fresh = self.op(format!(
            "call ptr @pruv_node_realloc_v1(ptr {data}, i64 {old}, i64 {new}, i64 {align})"
        ))?;
        if let Some(record) = record {
            self.handoff_put(&record, &fresh, new)?;
        }
        Ok(fresh)
    }

    /// `handoff_take` for an array whose element buffer may be a handed-off one.
    pub(super) fn take_array_handoff(&mut self, src: &V) -> R<Option<String>> {
        let tracked =
            self.m.tuple_handoffs || self.m.enum_handoffs && src.ty.as_deref() == Some(ARRAY_U8);
        tracked.then(|| self.handoff_take(&src.a)).transpose()
    }

    pub(super) fn put_array_handoff(
        &mut self,
        record: Option<String>,
        src: &V,
        data: &str,
        cap: &str,
    ) -> R<()> {
        let Some(record) = record else {
            return Ok(());
        };
        let size = buffer_size(src);
        let bytes = if size == 1 {
            cap.to_owned()
        } else {
            self.op(format!("mul i64 {cap}, {size}"))?
        };
        self.handoff_put(&record, data, &bytes)
    }

    fn handoff_take(&mut self, old: &str) -> R<String> {
        self.op(format!("call ptr @pruv_handoff_take(ptr {old})"))
    }

    fn handoff_put(&mut self, record: &str, data: &str, bytes: &str) -> R<()> {
        self.ins(format!(
            "call void @pruv_handoff_put(ptr {record}, ptr {data}, i64 {bytes})"
        ))
    }
}
