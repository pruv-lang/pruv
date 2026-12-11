#[path = "@MODULE@"]
mod implementation;

use micstreamgate_host::{Event, Fixture, StreamId, TestId, TrackId};
use std::io::{self, BufRead};

fn optional(word: &str) -> Option<i64> {
    (word != "-").then(|| word.parse().unwrap())
}

fn id(value: Option<i64>) -> String {
    value.map_or_else(|| "-".to_owned(), |value| value.to_string())
}

fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let words: Vec<&str> = line.split_ascii_whitespace().collect();
        let mine = TestId { id: words[0].parse().unwrap() };
        let stream = StreamId { id: words[1].parse().unwrap() };
        let tracks = words[7..]
            .iter()
            .map(|word| TrackId { id: word.parse().unwrap() })
            .collect();

        micstreamgate_host::load(Fixture {
            current: optional(words[2]).map(|id| TestId { id }),
            page: match words[3] {
                "0" => "speech",
                "1" => "appearance",
                "2" => "Speech",
                _ => "",
            },
            visible: words[4] == "1",
            tracks,
            change: optional(words[5])
                .map(|id| (TrackId { id }, optional(words[6]).map(|id| TestId { id }))),
            attached: None,
            level: 73,
            redraws: 0,
            events: Vec::new(),
        });
        let continuation = implementation::finish(mine, stream).map(|stream| stream.id);
        let state = micstreamgate_host::finish();
        let events = state.events.into_iter().map(|event| match event {
            Event::Current => "current".to_owned(),
            Event::Page => "page".to_owned(),
            Event::Visible => "visible".to_owned(),
            Event::Tracks(stream) => format!("tracks:{}", stream.id),
            Event::Stop(track) => format!("stop:{}", track.id),
            Event::Clear => "clear".to_owned(),
            Event::Level(value) => format!("level:{value}"),
            Event::Redraw => "redraw".to_owned(),
            Event::Attach(test, stream) => format!("attach:{}:{}", test.id, stream.id),
        }).collect::<Vec<_>>().join(",");
        println!("{} {} {} {} {} {}",
            id(continuation),
            id(state.current.map(|test| test.id)),
            id(state.attached.map(|stream| stream.id)),
            state.level,
            state.redraws,
            events,
        );
    }
}
