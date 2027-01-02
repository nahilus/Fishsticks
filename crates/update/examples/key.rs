//! `cargo run -p fs-update --example key -- FILE` makes the pair of keys that
//! signs updates. The secret one goes into FILE and is not shown. The public one
//! goes into `key.pub`, for the app.

use std::io::Write;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let file = std::env::args().nth(1).ok_or("Name a file for the secret key, outside this folder.")?;
    let keys = minisign::KeyPair::generate_unencrypted_keypair(minisign::KeyAlgorithm::Ed25519)?;
    // Never over an older key, which people's apps may still need.
    let mut secret = std::fs::File::create_new(&file)?;
    secret.write_all(keys.sk.to_box(None)?.into_string().as_bytes())?;
    std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/key.pub"), keys.pk.to_box()?.into_string())?;
    println!("The secret key is in {file}. The public key is in crates/update/key.pub.");
    Ok(())
}
