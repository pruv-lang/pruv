pub fn is_busy(status: &str, has_compacting: bool, compacting: bool) -> bool {
    status == "running" || status == "waiting-approval" || status == "stopping"
        || (has_compacting && compacting)
}

pub fn is_working(
    status: &str,
    has_compacting: bool,
    compacting: bool,
    has_delegating: bool,
    delegating: f64,
) -> bool {
    is_busy(status, has_compacting, compacting)
        || (has_delegating && delegating != 0.0 && !delegating.is_nan())
}

pub fn is_row_working(
    status: &str,
    has_compacting: bool,
    compacting: bool,
    has_delegating: bool,
    delegating: f64,
) -> bool {
    is_working(status, has_compacting, compacting, has_delegating, delegating)
        && status != "waiting-approval"
}
