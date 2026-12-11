pub struct Metadata {
    pub dev: f64,
    pub ino: f64,
    pub size: f64,
    pub mtime_ms: f64,
}

pub struct FileIdentity {
    pub target: Metadata,
    pub entry: Metadata,
    pub symbolic_link: bool,
}

pub struct Observation {
    pub metadata: Metadata,
    pub regular_file: bool,
    pub symbolic_link: bool,
}

pub fn matches_file(expected: &FileIdentity, info: &Observation) -> bool {
    info.regular_file
        && expected.target.dev == info.metadata.dev
        && expected.target.ino == info.metadata.ino
        && expected.target.size == info.metadata.size
        && expected.target.mtime_ms == info.metadata.mtime_ms
}

pub fn same_entry(expected: &FileIdentity, info: &Observation) -> bool {
    info.symbolic_link == expected.symbolic_link
        && info.metadata.dev == expected.entry.dev
        && info.metadata.ino == expected.entry.ino
        && info.metadata.size == expected.entry.size
        && info.metadata.mtime_ms == expected.entry.mtime_ms
}
