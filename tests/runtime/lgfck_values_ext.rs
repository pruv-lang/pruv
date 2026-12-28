pub struct Handle(pub i64);
impl Drop for Handle {
    fn drop(&mut self) {}
}
pub fn mk_handle() -> Handle {
    Handle(0)
}
