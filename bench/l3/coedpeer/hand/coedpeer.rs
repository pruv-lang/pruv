// LMAP-VO hand Rust: colorOf (:278-280), roleOf (:283-290), needEdit (:292-297), the peerOf same-source check
// (:300-308), nameOf (:310-313), nameWire (:316-320), peersOf (:323-328), behind (:566-571) and the scopeRole cache
// decision (:737-755) of Lair b62841135 src/backend/coedit.ts. Host keeps: sha256 (passes the first digest byte),
// Date.now, deps.scope / deps.projectRegistered answers, the peers / scope cache Maps, WireError text, lastSeen.

/// shared/comments-types.ts:19
pub const COEDIT_COLORS: u8 = 8;
/// coedit.ts:23
pub const SCOPE_CACHE_MS: i64 = 3000;
/// coedit.ts:751 prune threshold
pub const SCOPE_CACHE_MAX: usize = 500;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Owner, Participant }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role { Owner, Editor, Viewer }

/// A participant's role in one project (CollabScope.roles values).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Access { Editor, Viewer }

pub enum Actor {
    Owner { key: String, place: String, read_only: bool },
    Participant { key: String, person_id: String, name: String },
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Wire { Owner, OwnerWindow, OwnerAt { place: String } }

pub struct Peer {
    pub client_id: String,
    pub actor: Actor,
    /// sha256(personId)[0], host-computed (unused for owners).
    pub hash0: u8,
    pub role: Role,
    pub anchor: Option<usize>,
    pub head: Option<usize>,
    pub version: Option<usize>,
}

pub struct PeerOut {
    pub client_id: String,
    pub name: String,
    pub name_i18n: Option<Wire>,
    pub role: Role,
    pub color: u8,
    pub anchor: Option<usize>,
    pub head: Option<usize>,
    pub version: Option<usize>,
}

/// The host's deps.scope answer.
pub struct Scope {
    pub owner: bool,
    pub role: Option<Access>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Refuse { SharedProjectOnly, ViewOnlyDevice, NoEditPermission, MixedLineEndings }

pub struct RoleOf {
    pub role: Role,
    pub can_edit: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Behind { Updates { from: usize }, Same, Reset }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ScopeStep { NotShared, Lookup, Hit, Fetch, Stale, Retry, Store }

fn kind_of(actor: &Actor) -> Kind {
    match actor {
        Actor::Owner { .. } => Kind::Owner,
        Actor::Participant { .. } => Kind::Participant,
    }
}

pub fn color_of(kind: Kind, hash0: u8) -> u8 {
    match kind {
        Kind::Owner => 0,
        Kind::Participant => hash0 % (COEDIT_COLORS - 1) + 1,
    }
}

pub fn role_of(registered: bool, actor: &Actor, scope: &Scope) -> Result<RoleOf, Refuse> {
    if !registered {
        return Err(Refuse::SharedProjectOnly);
    }
    if scope.owner {
        let read_only = match actor {
            Actor::Owner { read_only, .. } => *read_only,
            Actor::Participant { .. } => false,
        };
        return Ok(RoleOf { role: Role::Owner, can_edit: !read_only });
    }
    match scope.role {
        None => Err(Refuse::SharedProjectOnly),
        Some(Access::Editor) => Ok(RoleOf { role: Role::Editor, can_edit: true }),
        Some(Access::Viewer) => Ok(RoleOf { role: Role::Viewer, can_edit: false }),
    }
}

pub fn need_edit(registered: bool, actor: &Actor, scope: &Scope, mixed: bool) -> Result<Role, Refuse> {
    let got = role_of(registered, actor, scope)?;
    if !got.can_edit {
        return Err(match actor {
            Actor::Owner { .. } => Refuse::ViewOnlyDevice,
            Actor::Participant { .. } => Refuse::NoEditPermission,
        });
    }
    if mixed {
        return Err(Refuse::MixedLineEndings);
    }
    Ok(got.role)
}

pub fn same_peer(peer: &Actor, actor: &Actor) -> bool {
    match (peer, actor) {
        (Actor::Owner { key: a, .. }, Actor::Owner { key: b, .. }) => a == b,
        (Actor::Participant { key: a, person_id: p, .. }, Actor::Participant { key: b, person_id: q, .. }) => a == b && p == q,
        _ => false,
    }
}

pub fn name_of(actor: &Actor, for_participants: bool) -> String {
    match actor {
        Actor::Participant { name, .. } => name.clone(),
        Actor::Owner { place, .. } => {
            if for_participants {
                return String::from("소유자");
            }
            let prefix: &str = "소유자 · ";
            let mut out = String::with_capacity(prefix.len() + place.len());
            out.push_str(prefix);
            out.push_str(place);
            out
        }
    }
}

pub fn name_wire(actor: &Actor, for_participants: bool) -> Option<Wire> {
    match actor {
        Actor::Participant { .. } => None,
        Actor::Owner { key, place, .. } => {
            if for_participants {
                return Some(Wire::Owner);
            }
            if key == "window" {
                Some(Wire::OwnerWindow)
            } else {
                Some(Wire::OwnerAt { place: place.clone() })
            }
        }
    }
}

pub fn peers_of(peers: &[Peer], for_participants: bool) -> Vec<PeerOut> {
    let mut out = Vec::with_capacity(peers.len());
    for peer in peers {
        out.push(PeerOut {
            client_id: peer.client_id.clone(),
            name: name_of(&peer.actor, for_participants),
            name_i18n: name_wire(&peer.actor, for_participants),
            role: peer.role,
            color: color_of(kind_of(&peer.actor), peer.hash0),
            anchor: peer.anchor,
            head: peer.head,
            version: peer.version,
        });
    }
    out
}

pub fn behind(version: usize, buf_version: usize, history_base: usize) -> Behind {
    if version < buf_version && version >= history_base {
        return Behind::Updates { from: version - history_base };
    }
    if version == buf_version {
        return Behind::Same;
    }
    Behind::Reset
}

/// :738 before the attempts.
pub fn scope_begin(registered: bool) -> ScopeStep {
    if registered { ScopeStep::Lookup } else { ScopeStep::NotShared }
}

/// :740-743 one attempt's cache read; `cached_at` is the host cache entry's `at` for the actor key.
pub fn scope_lookup(attempt: usize, cached_at: Option<i64>, now: i64) -> ScopeStep {
    if attempt >= 2 {
        return ScopeStep::Stale;
    }
    match cached_at {
        // `now - at <= 3000` as a compare against `now - 3000` (no subtraction on the host value)
        Some(at) if at >= now - SCOPE_CACHE_MS => ScopeStep::Hit,
        _ => ScopeStep::Fetch,
    }
}

/// :746-750 after deps.scope settled.
pub fn scope_fetched(fetched: bool, gen_before: u64, gen_now: u64, registered: bool) -> ScopeStep {
    if !fetched {
        return ScopeStep::NotShared;
    }
    if gen_before != gen_now {
        return ScopeStep::Retry;
    }
    if !registered {
        return ScopeStep::NotShared;
    }
    ScopeStep::Store
}

/// :751 cache positions (insertion order, after the store) the host deletes.
pub fn scope_prune(ats: &[i64], now: i64) -> Vec<usize> {
    let mut drop = Vec::new();
    if ats.len() <= SCOPE_CACHE_MAX {
        return drop;
    }
    for (i, at) in ats.iter().enumerate() {
        if *at < now - SCOPE_CACHE_MS {
            drop.push(i);
        }
    }
    drop
}
