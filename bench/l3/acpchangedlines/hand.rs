pub fn changed_total(previous: usize, lines: usize, head: usize, tail: usize) -> usize {
    previous + ((lines - head) - tail)
}
