use std::cell::RefCell;

#[derive(Clone, Copy)]
pub struct Fixture {
    pub owner: i64,
    pub submenu: i64,
    pub open: bool,
    pub owner_left: f64,
    pub bounds: (f64, f64, f64, f64),
}

pub enum Read {
    Open(i64),
    Owner(i64),
    Submenu(i64),
}

thread_local! {
    static HOST: RefCell<Option<(Fixture, Vec<Read>)>> = const { RefCell::new(None) };
}

pub fn load(fixture: Fixture) {
    HOST.with_borrow_mut(|slot| assert!(slot.replace((fixture, Vec::new())).is_none()));
}

pub fn finish() -> Vec<Read> {
    HOST.with_borrow_mut(|slot| slot.take().unwrap().1)
}

fn access<T>(read: Read, action: impl FnOnce(&Fixture) -> T) -> T {
    HOST.with_borrow_mut(|slot| {
        let (fixture, reads) = slot.as_mut().unwrap();
        reads.push(read);
        action(fixture)
    })
}

pub fn submenu_open(id: i64) -> bool {
    access(Read::Open(id), |fixture| {
        assert_eq!(id, fixture.submenu);
        fixture.open
    })
}

pub fn owner_left(id: i64) -> f64 {
    access(Read::Owner(id), |fixture| {
        assert_eq!(id, fixture.owner);
        fixture.owner_left
    })
}

pub fn submenu_bounds(id: i64) -> (f64, f64, f64, f64) {
    access(Read::Submenu(id), |fixture| {
        assert_eq!(id, fixture.submenu);
        fixture.bounds
    })
}
