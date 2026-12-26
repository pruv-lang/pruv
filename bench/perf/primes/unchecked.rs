// This is matched.rs with hot-loop runtime checks removed by hand (same algorithm, same results).
// Atkin sieve from reference.rs; eleven-slot decimal trie arena.
struct Sieve {
    limit: usize,
    prime: Vec<bool>,
}

// SAFETY (all unchecked `prime` accesses): `new` is the only constructor, so prime.len() == limit + 1, and every index
// used below is at most limit.
impl Sieve {
    fn new(limit: usize) -> Sieve {
        Sieve {
            limit,
            prime: vec![false; limit + 1],
        }
    }

    fn to_list(&self) -> Vec<usize> {
        let mut result = vec![2, 3];
        for p in 5..=self.limit {
            if unsafe { *self.prime.get_unchecked(p) } {
                result.push(p);
            }
        }
        result
    }

    fn omit_squares(&mut self) -> &Self {
        let mut r = 5;
        while r * r < self.limit {
            if unsafe { *self.prime.get_unchecked(r) } {
                let mut i = r * r;
                while i < self.limit {
                    unsafe { *self.prime.get_unchecked_mut(i) = false; }
                    i += r * r;
                }
            }
            r += 1;
        }
        self
    }

    fn step1(&mut self, x: usize, y: usize) {
        let n = (4 * x * x) + (y * y);
        if n <= self.limit && (n % 12 == 1 || n % 12 == 5) {
            unsafe {
                let p = self.prime.get_unchecked_mut(n);
                *p = !*p;
            }
        }
    }

    fn step2(&mut self, x: usize, y: usize) {
        let n = (3 * x * x) + (y * y);
        if n <= self.limit && n % 12 == 7 {
            unsafe {
                let p = self.prime.get_unchecked_mut(n);
                *p = !*p;
            }
        }
    }

    fn step3(&mut self, x: usize, y: usize) {
        let n = (3 * x * x) - (y * y);
        if x > y && n <= self.limit && n % 12 == 11 {
            unsafe {
                let p = self.prime.get_unchecked_mut(n);
                *p = !*p;
            }
        }
    }

    fn loop_y(&mut self, x: usize) {
        let mut y = 1;
        while y * y < self.limit {
            self.step1(x, y);
            self.step2(x, y);
            self.step3(x, y);
            y += 1;
        }
    }

    fn loop_x(&mut self) {
        let mut x = 1;
        while x * x < self.limit {
            self.loop_y(x);
            x += 1;
        }
    }

    fn calc(&mut self) -> &Self {
        self.loop_x();
        self.omit_squares()
    }
}


pub fn bench(_data: &[u8], n: i64) -> Vec<i64> {
    if !(5..=5_000_000).contains(&n) { return vec![]; }
    let n = n as usize;
    let mut sieve = Sieve::new(n);
    let primes = sieve.calc().to_list();
    let cap = n / 10 + primes.len() + 2;
    let mut arena = vec![0i64; cap * 11];
    let mut used = 1;
    // SAFETY (unchecked `arena` accesses): trie nodes are the root, at most n / 10 proper decimal prefixes and at most
    // primes.len() full primes, so every node index is below cap and node * 11 + 10 < arena.len(). `divisor` is a power
    // of ten no larger than `value`, so it is never zero.
    for value in primes {
        let mut divisor = 1;
        while unsafe { value.checked_div(divisor).unwrap_unchecked() >= 10 } { divisor *= 10; }
        let mut node = 0;
        while divisor > 0 {
            let slot = node * 11 + value / divisor % 10;
            if unsafe { *arena.get_unchecked(slot) == 0 } {
                unsafe { *arena.get_unchecked_mut(slot) = used as i64; }
                used += 1;
            }
            node = unsafe { *arena.get_unchecked(slot) as usize };
            divisor /= 10;
        }
        unsafe { *arena.get_unchecked_mut(node * 11 + 10) = value as i64; }
    }
    let prefix = if n >= 5_000_000 { 32338 } else { 323 };
    let mut divisor = if n >= 5_000_000 { 10000 } else { 100 };
    let mut node = 0;
    while divisor > 0 {
        node = arena[node * 11 + prefix / divisor % 10] as usize;
        if node == 0 { return vec![]; }
        divisor /= 10;
    }
    let mut queue = std::collections::VecDeque::new();
    queue.push_back(node);
    let mut out = Vec::new();
    while let Some(top) = queue.pop_front() {
        // SAFETY: `top` is a node index stored in the trie, so it is below cap.
        let value = unsafe { *arena.get_unchecked(top * 11 + 10) };
        if value > 0 { out.push(value); }
        for digit in 0..10 {
            let child = unsafe { *arena.get_unchecked(top * 11 + digit) };
            if child > 0 { queue.push_back(child as usize); }
        }
    }
    out
}
