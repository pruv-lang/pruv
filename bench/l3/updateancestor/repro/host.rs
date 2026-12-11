// Minimal types for the isolated compiler probes.
#[derive(Clone, Debug, PartialEq)]
pub struct BorrowedService<'a> {
    pub script: &'a [u8],
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScalarService {
    pub recorded_pid: i64,
}

pub fn observes(service: &ScalarService, pid: i64) -> bool {
    service.recorded_pid == pid
}

pub fn candidate_exists(candidate: i64) -> bool {
    candidate == 12
}
