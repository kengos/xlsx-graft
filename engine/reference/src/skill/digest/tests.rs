//! Tests of [`of`] against the SHA-256 test vectors that NIST publishes.

use super::*;

#[test]
fn of_no_bytes_gives_the_sha_256_of_the_empty_input_and_size_0() {
    assert_eq!(
        of(b""),
        Digest {
            value: "sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
                .to_owned(),
            size: 0,
        }
    );
}

#[test]
fn of_abc_gives_its_sha_256_in_lowercase_hex_and_size_3() {
    assert_eq!(
        of(b"abc"),
        Digest {
            value: "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
                .to_owned(),
            size: 3,
        }
    );
}
