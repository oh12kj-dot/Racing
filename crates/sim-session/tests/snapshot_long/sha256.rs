//! Standard SHA-256 acceleration for the Stage 2 test binary only.
//! The portable sim-snapshot implementation and the canonical body are unchanged.

#[cfg(target_arch = "x86_64")]
mod x86 {
    use std::arch::x86_64::*;

    // Use the existing implementation's constants without modifying its
    // unsafe-free crate or maintaining a second table. Only the constants
    // are used here; the actual fallback calls that crate's exported API.
    #[allow(dead_code)]
    mod constants {
        include!("../../../sim-snapshot/src/fingerprint.rs");
        pub(super) const ROUND: [u32; 64] = K;
    }

    #[target_feature(enable = "sha,ssse3")]
    fn compress(abef: &mut __m128i, cdgh: &mut __m128i, bytes: &[u8; 64]) {
        let old_abef = *abef;
        let old_cdgh = *cdgh;
        let endian = _mm_setr_epi8(3, 2, 1, 0, 7, 6, 5, 4, 11, 10, 9, 8, 15, 14, 13, 12);
        let mut schedule = [_mm_setzero_si128(); 4];
        for group in 0..16 {
            let k = group % 4;
            let msg = if group < 4 {
                // The first four groups load exactly one 16-byte lane each.
                let v = unsafe { _mm_loadu_si128(bytes.as_ptr().add(group * 16).cast()) };
                _mm_shuffle_epi8(v, endian)
            } else {
                // Four words of FIPS SHA-256 expansion:
                // sigma1(W[t-2]) + W[t-7] + sigma0(W[t-15]) + W[t-16].
                let m1 = _mm_sha256msg1_epu32(schedule[k], schedule[(k + 1) % 4]);
                let lag7 = _mm_alignr_epi8::<4>(schedule[(k + 3) % 4], schedule[(k + 2) % 4]);
                _mm_sha256msg2_epu32(_mm_add_epi32(m1, lag7), schedule[(k + 3) % 4])
            };
            schedule[k] = msg;
            // group <= 15 => the last load ends at ROUND's final word.
            let constant =
                unsafe { _mm_loadu_si128(constants::ROUND.as_ptr().add(group * 4).cast()) };
            let wk = _mm_add_epi32(msg, constant);
            *cdgh = _mm_sha256rnds2_epu32(*cdgh, *abef, wk);
            *abef = _mm_sha256rnds2_epu32(*abef, *cdgh, _mm_shuffle_epi32::<0x0E>(wk));
        }
        *abef = _mm_add_epi32(*abef, old_abef);
        *cdgh = _mm_add_epi32(*cdgh, old_cdgh);
    }

    /// Requires x86 SHA and SSSE3, checked by the public wrapper.
    #[target_feature(enable = "sha,ssse3")]
    pub(super) fn digest(data: &[u8]) -> [u8; 32] {
        let words = [
            0x6a09e667_u32,
            0xbb67ae85,
            0x3c6ef372,
            0xa54ff53a,
            0x510e527f,
            0x9b05688c,
            0x1f83d9ab,
            0x5be0cd19,
        ];
        // The SHA round instruction uses low-to-high lanes F,E,B,A and H,G,D,C.
        let h0 = unsafe { _mm_loadu_si128(words.as_ptr().cast()) };
        let h1 = unsafe { _mm_loadu_si128(words.as_ptr().add(4).cast()) };
        let swapped = _mm_shuffle_epi32::<0xB1>(h0);
        let reversed = _mm_shuffle_epi32::<0x1B>(h1);
        let mut abef = _mm_unpacklo_epi64(_mm_srli_si128::<8>(reversed), swapped);
        let mut cdgh = _mm_unpacklo_epi64(reversed, _mm_srli_si128::<8>(swapped));

        let blocks = data.chunks_exact(64);
        let remainder = blocks.remainder();
        for block in blocks {
            compress(
                &mut abef,
                &mut cdgh,
                block.try_into().expect("64-byte block"),
            );
        }
        let mut tail = [0; 128];
        tail[..remainder.len()].copy_from_slice(remainder);
        tail[remainder.len()] = 0x80;
        let end = if remainder.len() < 56 { 64 } else { 128 };
        let bit_length = (data.len() as u64).wrapping_mul(8);
        tail[end - 8..end].copy_from_slice(&bit_length.to_be_bytes());
        for block in tail[..end].chunks_exact(64) {
            compress(
                &mut abef,
                &mut cdgh,
                block.try_into().expect("64-byte padding block"),
            );
        }

        let first = _mm_shuffle_epi32::<0x1B>(abef);
        let second = _mm_shuffle_epi32::<0xB1>(cdgh);
        let h0 = _mm_unpacklo_epi64(first, _mm_srli_si128::<8>(second));
        let h1 = _mm_unpacklo_epi64(_mm_srli_si128::<8>(first), second);
        let mut bytes = [0u8; 32];
        let endian = _mm_setr_epi8(3, 2, 1, 0, 7, 6, 5, 4, 11, 10, 9, 8, 15, 14, 13, 12);
        // Two disjoint, in-bounds 16-byte stores, no alignment required.
        unsafe {
            _mm_storeu_si128(bytes.as_mut_ptr().cast(), _mm_shuffle_epi8(h0, endian));
            _mm_storeu_si128(
                bytes.as_mut_ptr().add(16).cast(),
                _mm_shuffle_epi8(h1, endian),
            );
        }
        bytes
    }
}

pub(super) fn accelerated() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        std::is_x86_feature_detected!("sha") && std::is_x86_feature_detected!("ssse3")
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        false
    }
}

pub(super) fn digest(data: &[u8]) -> [u8; 32] {
    #[cfg(target_arch = "x86_64")]
    if accelerated() {
        // Runtime detection guards the target features for every CPU.
        return unsafe { x86::digest(data) };
    }
    sim_snapshot::sha256(data)
}

#[test]
fn same_standard_sha256_on_padding_boundaries_and_bit_change() {
    let known = [
        (
            b"".as_slice(),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        ),
        (
            b"abc".as_slice(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        ),
        (
            b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq".as_slice(),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
        ),
    ];
    for (input, expected) in known {
        assert_eq!(super::hex(&digest(input)), expected);
        assert_eq!(digest(input), sim_snapshot::sha256(input));
    }
    let mut bytes: Vec<u8> = (0..4097u32)
        .map(|i| ((i * 131 + i / 11) % 256) as u8)
        .collect();
    for n in (0..=140).chain([255, 256, 257, 511, 512, 513, 4095, 4096, 4097]) {
        assert_eq!(
            digest(&bytes[..n]),
            sim_snapshot::sha256(&bytes[..n]),
            "length {n}"
        );
    }
    let previous = digest(&bytes);
    bytes[2048] ^= 0x20;
    assert_ne!(digest(&bytes), previous);
    assert_eq!(digest(&bytes), sim_snapshot::sha256(&bytes));
}
