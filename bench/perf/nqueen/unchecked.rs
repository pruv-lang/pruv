// This is matched.rs with hot-loop runtime checks removed by hand (same algorithm, same results).
// plb2 nqueen (src/rust/nqueen.rs), algorithm and types unchanged from reference.rs; only the entry point is new.
// Result: [number of solutions].

pub fn nq_solve(n: usize) -> usize {
	// Cold guard: matched.rs panics on n == 0 at its first index; this keeps the unchecked accesses sound.
	assert!(n > 0);
	let mut a: Vec<i32> = vec![-1; n];
	let mut l: Vec<i32> = vec![0; n];
	let mut c: Vec<i32> = vec![0; n];
	let mut r: Vec<i32> = vec![0; n];
	let mut m = 0;
	let y0 = (1<<n) - 1;
	let mut k: usize = 0;
	// SAFETY (all unchecked accesses): the four vectors have length n and 0 <= k < n. `k` grows only while k < n - 1,
	// and `k - 1` is used only right after that increment.
	loop {
		let y = unsafe { (*l.get_unchecked(k) | *c.get_unchecked(k) | *r.get_unchecked(k)) & y0 };
		if (y ^ y0) >> (unsafe { *a.get_unchecked(k) } + 1) != 0 {
			let mut i = unsafe { *a.get_unchecked(k) } + 1;
			while i < n as i32 && (y & (1<<i)) != 0 {
				i += 1;
			}
			if k < n - 1 {
				let z = 1<<i;
				unsafe { *a.get_unchecked_mut(k) = i; }
				k += 1;
				unsafe {
					*l.get_unchecked_mut(k) = (*l.get_unchecked(k-1)|z)<<1;
					*c.get_unchecked_mut(k) = *c.get_unchecked(k-1)|z;
					*r.get_unchecked_mut(k) = (*r.get_unchecked(k-1)|z)>>1;
				}
			} else {
				m += 1;
				if k == 0 {
					break;
				}
				k -= 1;
			}
		} else {
			unsafe { *a.get_unchecked_mut(k) = -1; }
			if k == 0 {
				break;
			}
			k -= 1;
		}
	}
	return m;
}

pub fn bench(_data: &[u8], n: i64) -> Vec<i64> {
	vec![nq_solve(n as usize) as i64]
}
