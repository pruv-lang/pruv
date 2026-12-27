use super::*;

impl<'a> FnGen<'a> {
    /// Element assignment into the native vector whose header is at `ptr`: drop the old
    /// element once, then move `new` in. A failed bounds guard still frees `new`. With
    /// `park`, the old element is moved to `park[index]` instead, for the caller to drop.
    pub(super) fn vec_slot_replace(
        &mut self,
        ptr: &str,
        elem: &str,
        index: &str,
        new: V,
        park: Option<&str>,
    ) -> R<()> {
        let lt = if elem == "bool" {
            "i8".into()
        } else {
            lty(elem)
        };
        let pending = self.temps.last().map_or(0, Vec::len);
        if self.vec_slot_owner(&new) {
            self.temps.last_mut().unwrap().push(new.clone());
        }
        let header = self.op(format!("load {ARR}, ptr {ptr}"))?;
        let vec = NativeVec::unpack(self, &header, false)?;
        self.vec_slot_guard(&vec, index)?;
        let slot = vec.slot(self, &lt, index)?;
        let raw = self.vec_slot_value(elem, &new)?;
        if self.is_ext(elem) {
            match park {
                None => self.drop_agg_slot(elem, &slot)?,
                Some(park) => {
                    let old = self.op(format!("load {lt}, ptr {slot}"))?;
                    let cell = self.op(format!(
                        "getelementptr inbounds {lt}, ptr {park}, i64 {index}"
                    ))?;
                    self.ins(format!("store {lt} {old}, ptr {cell}"))?;
                }
            }
        }
        self.ins(format!("store {lt} {raw}, ptr {slot}"))?;
        self.temps.last_mut().unwrap().truncate(pending);
        Ok(())
    }
}
