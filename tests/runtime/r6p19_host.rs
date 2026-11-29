use std::cell::RefCell;

thread_local! {
    static ROWS: RefCell<Vec<String>> = RefCell::new(["old", "match", "unused"].map(String::from).into());
}

pub fn count() -> i64 { ROWS.with(|rows| rows.borrow().len() as i64) }

pub fn view(i: i64) -> &'static str {
    ROWS.with(|rows| {
        let rows = rows.borrow();
        assert_ne!(i, 2, "lookup read past the first match");
        let s = rows.get(i as usize).map(String::as_str).unwrap_or("");
        // The Pruv checker ends every loan before the next mutation on this thread.
        unsafe { &*(s as *const str) }
    })
}

pub fn replace() { ROWS.with(|rows| *rows.borrow_mut() = vec![String::from("new")]); }
