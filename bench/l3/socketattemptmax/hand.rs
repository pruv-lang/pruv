pub fn latest(previous: usize, incoming: usize) -> usize {
    if incoming > previous { incoming } else { previous }
}
