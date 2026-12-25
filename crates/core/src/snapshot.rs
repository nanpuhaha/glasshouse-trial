use crate::{CORE_VERSION, State};

/// 상태 전체를 바이트로 적는다. 플랫폼과 상관없이 같은 상태는 같은 바이트다.
pub fn save(s: &State) -> Vec<u8> {
    let mut out = CORE_VERSION.to_le_bytes().to_vec();
    out.extend(body(s));
    out
}

pub fn load(bytes: &[u8]) -> Result<State, String> {
    let (ver, rest) = bytes.split_first_chunk::<4>().ok_or("스냅샷이 너무 짧음")?;
    let ver = u32::from_le_bytes(*ver);
    if ver != CORE_VERSION {
        return Err(format!("스냅샷의 코어 버전 {ver}, 지금은 {CORE_VERSION}"));
    }
    postcard::from_bytes(rest).map_err(|e| format!("스냅샷을 읽지 못함: {e}"))
}

/// 상태 해시(FNV-1a 64). 스냅샷 바이트로 재므로 상태에 필드를 더하면 저절로 포함된다.
pub fn hash(s: &State) -> u64 {
    fnv(&body(s))
}

pub fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ *b as u64).wrapping_mul(0x0100_0000_01b3)
    })
}

#[expect(clippy::expect_used, reason = "메모리에 적는 직렬화라 실패하지 않는다")]
fn body(s: &State) -> Vec<u8> {
    postcard::to_allocvec(s).expect("상태 직렬화")
}
