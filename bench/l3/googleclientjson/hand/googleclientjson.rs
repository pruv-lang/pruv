pub type Text = Vec<u16>;

#[derive(Debug)]
pub enum Json {
    Null,
    Bool(bool),
    Number(f64),
    Text(Text),
    Array(Vec<Json>),
    Object(Vec<Property>),
}

#[derive(Debug)]
pub struct Property {
    pub key: Text,
    pub value: Json,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error { NotJson, ServiceAccount, UserToken, NoClient, BadClientId }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind { Installed, Web }

#[derive(Debug, PartialEq, Eq)]
pub struct Client<'a> {
    pub kind: Kind,
    pub client_id: &'a [u16],
    pub secret: Option<&'a [u16]>,
    pub redirect_uris: Vec<&'a [u16]>,
}

pub const SUFFIX: &[u16] = &[
    46, 97, 112, 112, 115, 46, 103, 111, 111, 103, 108, 101, 117, 115,
    101, 114, 99, 111, 110, 116, 101, 110, 116, 46, 99, 111, 109,
];

fn ascii_eq(units: &[u16], ascii: &[u8]) -> bool {
    units.len() == ascii.len() && units.iter().zip(ascii).all(|(&a, &b)| a == u16::from(b))
}

fn get<'a>(record: &'a [Property], name: &[u8]) -> Option<&'a Json> {
    record.iter().find(|p| ascii_eq(&p.key, name)).map(|p| &p.value)
}

fn bad_character(unit: u16) -> bool {
    unit <= 0x0020 || (unit >= 0x007f && unit <= 0x00a0) || unit == 0x1680
        || (unit >= 0x2000 && unit <= 0x200a) || unit == 0x2028 || unit == 0x2029
        || unit == 0x202f || unit == 0x205f || unit == 0x3000 || unit == 0xfeff
}

pub fn valid_client_id(id: &[u16], suffix: &[u16]) -> bool {
    let n = id.len();
    if n == 0 || n > 256 {
        return false;
    }
    let mut i = 0;
    while i < n {
        if bad_character(id[i]) {
            return false;
        }
        i += 1;
    }
    let end = suffix.len();
    if end > n {
        return false;
    }
    id[n - end..] == *suffix
}

pub fn retain_secret(secret: &[u16]) -> bool {
    !secret.is_empty() && secret.len() <= 512
}

#[derive(Debug)]
pub struct ParseFailure;

pub fn decide(decoded: &Result<Json, ParseFailure>) -> Result<Client<'_>, Error> {
    let Ok(Json::Object(root)) = decoded else {
        return Err(Error::NotJson);
    };

    if let Some(Json::Text(kind)) = get(root, b"type") {
        if ascii_eq(kind, b"service_account") {
            return Err(Error::ServiceAccount);
        }
    }
    if get(root, b"refresh_token").is_some() {
        return Err(Error::UserToken);
    }

    let (kind, client) = if let Some(Json::Object(record)) = get(root, b"installed") {
        (Kind::Installed, record)
    } else if let Some(Json::Object(record)) = get(root, b"web") {
        (Kind::Web, record)
    } else {
        return Err(Error::NoClient);
    };
    let Some(Json::Text(client_id)) = get(client, b"client_id") else {
        return Err(Error::BadClientId);
    };
    if !valid_client_id(client_id, SUFFIX) {
        return Err(Error::BadClientId);
    }
    let secret = match get(client, b"client_secret") {
        Some(Json::Text(s)) if retain_secret(s) => Some(s.as_slice()),
        _ => None,
    };
    let redirect_uris = match get(client, b"redirect_uris") {
        Some(Json::Array(uris)) if uris.iter().all(|item| matches!(item, Json::Text(_))) => {
            uris.iter().take(32).map(|item| match item {
                Json::Text(uri) => uri.as_slice(),
                _ => unreachable!("all URI elements were validated"),
            }).collect()
        }
        _ => Vec::new(),
    };
    Ok(Client { kind, client_id, secret, redirect_uris })
}
