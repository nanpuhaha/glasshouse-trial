use serde::{Deserialize, Serialize};

/// 전투의 유일한 난수(SplitMix64). 상태가 곧 스냅샷의 일부다.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rng(u64);

impl Rng {
    pub const fn new(seed: u64) -> Self {
        Rng(seed)
    }
    pub const fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// 0 이상 n 미만. n이 0이면 0.
    pub const fn below(&mut self, n: u32) -> u32 {
        (((self.next_u64() >> 32) * n as u64) >> 32) as u32
    }
    /// lo 이상 hi 이하.
    pub const fn range(&mut self, lo: i32, hi: i32) -> i32 {
        lo + self.below((hi - lo + 1) as u32) as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_published_splitmix64_vector() {
        // SplitMix64, seed 1234567의 알려진 첫 값.
        assert_eq!(Rng::new(1_234_567).next_u64(), 6_457_827_717_110_365_317);
    }

    #[test]
    fn range_covers_both_ends() {
        let mut r = Rng::new(7);
        let v: Vec<_> = (0..200).map(|_| r.range(-1, 1)).collect();
        assert!(v.iter().all(|x| (-1..=1).contains(x)));
        assert!([-1, 0, 1].iter().all(|x| v.contains(x)));
    }
}
