#[path = "hand/googleclientjson.rs"]
mod hand;
#[cfg(not(hand_only))]
mod generated {
    include!("solution.rs");
}

use std::io::{self, BufRead};
#[cfg(hand_only)]
use hand::{Client, Error, Json, Kind, ParseFailure, Property};

fn read_text(token: &str) -> Vec<u16> {
    let hex = token.strip_prefix('s').unwrap();
    assert_eq!(hex.len() % 4, 0);
    (0..hex.len()).step_by(4).map(|i| u16::from_str_radix(&hex[i..i + 4], 16).unwrap()).collect()
}

#[cfg(hand_only)]
fn read_json(tokens: &mut std::str::SplitWhitespace<'_>) -> Json {
    let token = tokens.next().unwrap();
    let (tag, payload) = token.split_at(1);
    match tag {
        "n" if payload.is_empty() => Json::Null,
        "b" => Json::Bool(match payload { "0" => false, "1" => true, _ => panic!("bad bool tag") }),
        "d" => Json::Number(f64::from_bits(u64::from_str_radix(payload, 16).unwrap())),
        "s" => Json::Text(read_text(token)),
        "a" => Json::Array((0..payload.parse().unwrap()).map(|_| read_json(tokens)).collect()),
        "o" => Json::Object((0..payload.parse().unwrap()).map(|_| Property {
            key: read_text(tokens.next().unwrap()),
            value: read_json(tokens),
        }).collect()),
        _ => panic!("bad JSON tag"),
    }
}

#[cfg(hand_only)]
fn encode_text(units: &[u16]) -> String {
    use std::fmt::Write;
    let mut out = String::from("s");
    for unit in units { write!(out, "{unit:04x}").unwrap(); }
    out
}

#[cfg(hand_only)]
fn result(value: Result<Client<'_>, Error>) -> String {
    match value {
        Ok(c) => {
            let kind = match c.kind { Kind::Installed => "installed", Kind::Web => "web" };
            let mut fields = vec![
                "ok".to_owned(), kind.to_owned(), encode_text(c.client_id),
                c.secret.map_or_else(|| "-".to_owned(), encode_text),
                c.redirect_uris.len().to_string(),
            ];
            fields.extend(c.redirect_uris.into_iter().map(encode_text));
            fields.join(" ")
        }
        Err(e) => format!("err {}", match e {
            Error::NotJson => "not-json",
            Error::ServiceAccount => "service-account",
            Error::UserToken => "user-token",
            Error::NoClient => "no-client",
            Error::BadClientId => "bad-client-id",
        }),
    }
}

#[cfg(hand_only)]
fn run(line: &str) -> String {
    if let Some(probe) = line.strip_prefix("probe ") {
        let units = read_text(probe);
        return format!("{} {}", u8::from(hand::valid_client_id(&units, hand::SUFFIX)),
            u8::from(hand::retain_secret(&units)));
    }
    let decoded = if line == "failed" {
        Err(ParseFailure)
    } else {
        let mut tokens = line.split_whitespace();
        let value = read_json(&mut tokens);
        assert!(tokens.next().is_none());
        Ok(value)
    };
    result(hand::decide(&decoded))
}

#[cfg(not(hand_only))]
fn run(line: &str) -> String {
    let units = read_text(line.strip_prefix("probe ").unwrap());
    format!("{} {}", u8::from(generated::valid_client_id(&units, hand::SUFFIX)),
        u8::from(generated::retain_secret(&units)))
}

fn main() {
    for line in io::stdin().lock().lines() {
        println!("{}", run(&line.unwrap()));
    }
}
