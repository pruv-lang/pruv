use std::{cell::RefCell, mem};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TestId {
    pub id: i64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StreamId {
    pub id: i64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrackId {
    pub id: i64,
}

pub struct Fixture {
    pub current: Option<TestId>,
    pub page: &'static str,
    pub visible: bool,
    pub tracks: Vec<TrackId>,
    pub change: Option<(TrackId, Option<TestId>)>,
    pub attached: Option<StreamId>,
    pub level: i64,
    pub redraws: usize,
    pub events: Vec<Event>,
}

pub enum Event {
    Current,
    Page,
    Visible,
    Tracks(StreamId),
    Stop(TrackId),
    Clear,
    Level(i64),
    Redraw,
    Attach(TestId, StreamId),
}

thread_local! {
    static FIXTURE: RefCell<Option<Fixture>> = const { RefCell::new(None) };
}

pub fn load(fixture: Fixture) {
    FIXTURE.with_borrow_mut(|slot| assert!(slot.replace(fixture).is_none()));
}

pub fn finish() -> Fixture {
    FIXTURE.with_borrow_mut(|slot| slot.take().unwrap())
}

fn access<T>(action: impl FnOnce(&mut Fixture) -> T) -> T {
    FIXTURE.with_borrow_mut(|slot| action(slot.as_mut().unwrap()))
}

pub fn current_test() -> Option<TestId> {
    access(|state| {
        state.events.push(Event::Current);
        state.current
    })
}

pub fn current_page() -> &'static str {
    access(|state| {
        state.events.push(Event::Page);
        state.page
    })
}

pub fn page_visible() -> bool {
    access(|state| {
        state.events.push(Event::Visible);
        state.visible
    })
}

pub fn get_tracks(stream: StreamId) -> Vec<TrackId> {
    access(|state| {
        state.events.push(Event::Tracks(stream));
        mem::take(&mut state.tracks)
    })
}

pub fn stop(track: TrackId) {
    access(|state| {
        state.events.push(Event::Stop(track));
        if let Some((at, replacement)) = state.change {
            if track == at {
                state.current = replacement;
            }
        }
    });
}

pub fn clear_test() {
    access(|state| {
        state.events.push(Event::Clear);
        state.current = None;
    });
}

pub fn set_level(level: i64) {
    access(|state| {
        state.events.push(Event::Level(level));
        state.level = level;
    });
}

pub fn redraw() {
    access(|state| {
        state.events.push(Event::Redraw);
        state.redraws += 1;
    });
}

pub fn attach(test: TestId, stream: StreamId) {
    access(|state| {
        state.events.push(Event::Attach(test, stream));
        state.attached = Some(stream);
    });
}
