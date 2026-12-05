// Lair 85998d42, src/renderer/history-graph.ts.
pub fn lane_gap() -> i64 { 12 }
pub fn lane_colors() -> i64 { 8 }
pub fn pad_left() -> i64 { 14 }
pub fn pad_right() -> i64 { 10 }
pub fn lane_color(color: i64) -> i64 { color % lane_colors() }

pub fn graph_width(lanes: &[i64], cap: i64) -> i64 {
    let mut most = 1;
    let mut i = 0i64;
    while i < lanes.len() as i64 {
        let count = lanes[i as usize];
        if count > most { most = count; }
        i += 1;
    }
    if most > cap { most = cap; }
    pad_left() + (most - 1) * lane_gap() + pad_right()
}

fn fresh(next_color: &mut i64) -> i64 {
    let color = *next_color;
    *next_color = lane_color(color + 1);
    color
}

fn free(active: &[i64], reserved: bool) -> i64 {
    let mut at = if reserved { 1 } else { 0 };
    while at < active.len() as i64 {
        if active[at as usize] == -1 { return at; }
        at += 1;
    }
    at
}

fn put(active: &mut Vec<i64>, colors: &mut Vec<i64>, lane: i64, parent: i64, color: i64) {
    while active.len() as i64 <= lane {
        active.push(-1);
        colors.push(0);
    }
    active[lane as usize] = parent;
    colors[lane as usize] = color;
}

fn find(active: &[i64], parents: &Vec<String>, oid: &str) -> i64 {
    let mut at = 0i64;
    while at < active.len() as i64 {
        let p = active[at as usize];
        if p >= 0 {
            let awaited: &str = &parents[p as usize];
            if awaited == oid { return at; }
        }
        at += 1;
    }
    -1
}

pub fn layout(oids: &Vec<String>, parents: &Vec<String>, parent_ends: &[i64],
              head: &str, has_head: bool, more: bool) -> Vec<i64> {
    let n = oids.len() as i64;
    let mut output = Vec::with_capacity((10 * n + 2 * parents.len() as i64) as usize);
    let mut active = Vec::new();
    let mut colors = Vec::new();
    let mut reserved = has_head;
    let mut next_color = if has_head { 1 } else { 0 };
    let mut i = 0i64;
    let mut start = 0i64;
    while i < n {
        let oid: &str = &oids[i as usize];
        let is_head = has_head && oid == head;
        let mut lane = 0;
        let mut color = 0;
        if is_head {
            reserved = false;
        } else {
            lane = find(&active, parents, oid);
            if lane < 0 {
                lane = free(&active, reserved);
                color = fresh(&mut next_color);
            } else {
                color = colors[lane as usize];
            }
        }

        let end = parent_ends[i as usize];
        let row = output.len() as i64;
        let mut max_lane = lane;
        output.push(lane);
        output.push(color);
        output.push(0);
        output.push(i64::from(end - start > 1));
        output.push(i64::from(i == n - 1 && !more));

        let join_slot = output.len() as i64;
        output.push(0);
        let mut joins = 0;
        let mut at = 0i64;
        while at < active.len() as i64 {
            let p = active[at as usize];
            if p >= 0 {
                let awaited: &str = &parents[p as usize];
                if awaited == oid {
                    output.push(at);
                    output.push(colors[at as usize]);
                    joins += 1;
                    active[at as usize] = -1;
                    if at > max_lane { max_lane = at; }
                }
            }
            at += 1;
        }
        output[join_slot as usize] = joins;

        let through_slot = output.len() as i64;
        output.push(0);
        let mut through = 0;
        at = 0;
        while at < active.len() as i64 {
            if active[at as usize] >= 0 {
                output.push(at);
                output.push(colors[at as usize]);
                through += 1;
                if at > max_lane { max_lane = at; }
            }
            at += 1;
        }
        output[through_slot as usize] = through;

        output.push(end - start);
        let mut p = start;
        while p < end {
            let mut target = lane;
            let mut line_color = color;
            if p > start {
                let parent: &str = &parents[p as usize];
                target = find(&active, parents, parent);
                if target < 0 {
                    target = free(&active, reserved);
                    line_color = fresh(&mut next_color);
                } else {
                    line_color = colors[target as usize];
                }
            }
            put(&mut active, &mut colors, target, p, line_color);
            output.push(target);
            output.push(line_color);
            if target > max_lane { max_lane = target; }
            p += 1;
        }

        let mut kept = active.len() as i64;
        while kept > 0 && active[(kept - 1) as usize] == -1 {
            kept -= 1;
        }
        active.truncate(kept as usize);
        colors.truncate(kept as usize);
        output[(row + 2) as usize] = max_lane + 1;
        start = end;
        i += 1;
    }
    output
}
