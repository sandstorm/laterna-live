//! The Speed Editor sends nothing until the computer answered its challenge; the answer holds for some minutes.
//!
//! The algorithm is Sylvain Munaut's, who took the device apart: `bmd_kbd_auth` in bmd.py of
//! <https://github.com/smunaut/blackmagic-misc> (Apache-2.0, Copyright (C) 2021 Sylvain Munaut), ported here unchanged.

const EVEN: [u64; 8] = [
    0x3ae1206f97c10bc8,
    0x2a9ab32bebf244c6,
    0x20a6f8b8df9adf0a,
    0xaf80ece52cfc1719,
    0xec2ee2f7414fd151,
    0xb055adfd73344a15,
    0xa63d2e3059001187,
    0x751bf623f42e0dde,
];

const ODD: [u64; 8] = [
    0x3e22b34f502e7fde,
    0x24656b981875ab1c,
    0xa17f3456df7bf8c3,
    0x6df72e1941aef698,
    0x72226f011e66ab94,
    0x3831a3c606296b42,
    0xfd7ff81881332c89,
    0x61a3f6474ff236c6,
];

const MASK: u64 = 0xa79a63f585d37bf0;

/// The computer's answer to the device's `challenge`.
pub fn response(challenge: u64) -> u64 {
    let n = (challenge & 7) as u32;
    let mut v = challenge.rotate_right(8 * n);
    let key = if (v & 1) == ((0x78 >> n) & 1) {
        EVEN[n as usize]
    } else {
        v ^= v.rotate_right(8);
        ODD[n as usize]
    };
    v ^ (v.rotate_right(8) & MASK) ^ key
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (Computed with bmd.py's algorithm, as BigInts in TypeScript.)
    #[test]
    fn answers_as_bmd_py() {
        let known = [
            (0x0000000000000000, 0x3ae1206f97c10bc8),
            (0x0000000000000001, 0x2b9ab32bebf244c6),
            (0x0123456789abcdef, 0xe5c7b689e9967608),
            (0xfedcba9876543210, 0xc4a7da4761c769e8),
            (0x1122334455667788, 0xabd3311ac6f61e30),
            (0xdeadbeefcafebabf, 0x5e2d3b0c8a4688b0),
            (0x8000000000000006, 0x7d7ff8188135a889),
            (0x0000000000000007, 0x751bf623f42e0ade),
        ];
        for (challenge, answer) in known {
            assert_eq!(response(challenge), answer, "{:016x}", challenge);
        }
    }
}
