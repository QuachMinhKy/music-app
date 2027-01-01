// Match Python's seeded choices for the four effects with random glyphs.
pub struct Particles {
    state: [u32; 624],
    cursor: usize,
}
impl Particles {
    pub fn new(seed: usize) -> Self {
        let mut state = [0u32; 624];
        state[0] = 19650218;
        for i in 1..624 {
            let p = state[i - 1];
            state[i] = (p ^ (p >> 30))
                .wrapping_mul(1812433253)
                .wrapping_add(i as u32)
        }
        let mut i = 1;
        for round in 0..1247 {
            let p = state[i - 1];
            let first = round < 624;
            state[i] ^= (p ^ (p >> 30)).wrapping_mul(if first { 1664525 } else { 1566083941 });
            state[i] = if first {
                state[i].wrapping_add(seed as u32)
            } else {
                state[i].wrapping_sub(i as u32)
            };
            i += 1;
            if i == 624 {
                state[0] = state[623];
                i = 1
            }
        }
        state[0] = 1 << 31;
        Self { state, cursor: 0 }
    }
    fn next(&mut self) -> u32 {
        let i = self.cursor;
        let s = &mut self.state;
        let y = (s[i] & 0x80000000) | (s[(i + 1) % 624] & 0x7fffffff);
        s[i] = s[(i + 397) % 624] ^ (y >> 1) ^ if y & 1 == 1 { 0x9908b0df } else { 0 };
        self.cursor = (i + 1) % 624;
        let mut v = s[i];
        v ^= v >> 11;
        v ^= (v << 7) & 0x9d2c5680;
        v ^= (v << 15) & 0xefc60000;
        v ^ (v >> 18)
    }
    pub fn index(&mut self, n: usize) -> usize {
        loop {
            let r = (self.next() >> (n as u32).leading_zeros()) as usize;
            if r < n {
                return r;
            }
        }
    }
    pub fn sample(&mut self) -> f64 {
        ((self.next() >> 5) as f64 * 67108864. + (self.next() >> 6) as f64) / 9007199254740992.
    }
}
