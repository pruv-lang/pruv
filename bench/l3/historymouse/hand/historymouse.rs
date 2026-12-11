#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Target {
    NonElement,
    MatchingElement,
    OtherElement,
}

pub enum Route {
    Ignore,
    Back,
    Forward,
}

pub fn route(button: i64, remote: bool, target: Target) -> Route {
    if button != 3 && button != 4 {
        return Route::Ignore;
    }
    if remote {
        return Route::Ignore;
    }
    if target == Target::MatchingElement {
        return Route::Ignore;
    }
    if button == 3 {
        return Route::Back;
    }
    Route::Forward
}
