use micstreamgate_host::{
    attach, clear_test, current_page, current_test, get_tracks, page_visible, redraw, set_level,
    stop, StreamId, TestId, TrackId,
};

fn stop_tracks(tracks: &[TrackId]) {
    let mut index = 0;
    while index < tracks.len() {
        stop(tracks[index]);
        index += 1;
    }
}

fn finish_current(mine: TestId, stream: StreamId, visible_speech: bool) -> Option<StreamId> {
    if !visible_speech {
        stop_tracks(&get_tracks(stream));
        if current_test() == Some(mine) {
            clear_test();
            set_level(0);
            redraw();
        }
        return None;
    }
    attach(mine, stream);
    Some(stream)
}

fn finish_observed(mine: TestId, stream: StreamId, observed: Option<TestId>) -> Option<StreamId> {
    if observed != Some(mine) {
        stop_tracks(&get_tracks(stream));
        return None;
    }
    let visible_speech = current_page() == "speech" && page_visible();
    finish_current(mine, stream, visible_speech)
}

pub fn finish(mine: TestId, stream: StreamId) -> Option<StreamId> {
    finish_observed(mine, stream, current_test())
}
