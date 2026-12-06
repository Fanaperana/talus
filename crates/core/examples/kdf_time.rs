//! How long the default key derivation takes on this machine: `cargo run --release -p talus-core --example kdf_time`.
use std::time::Instant;
use talus_core::crypto::KdfParams;

fn main() {
    let p = KdfParams::new_default();
    let mut times = Vec::new();
    for _ in 0..5 {
        let t = Instant::now();
        p.derive(b"cackle cranial dumpling poncho starlight uncaring")
            .expect("derive");
        times.push(t.elapsed().as_millis());
    }
    times.sort_unstable();
    println!(
        "Argon2id 64 MiB, t=3, p=1: median {} ms (runs {:?})",
        times[2], times
    );
}
