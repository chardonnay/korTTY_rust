# Local rPGP RSA update

This directory contains the library source, normalized manifest, README and
dual license files from the published `pgp` 0.21.0 package at revision
`c2b192e52b2e7f99777196539ea79b37f1f9ff30`. The package archive has SHA-256
`ae70f4d9325a391db30d115d6191a7bb67cec856aa0bba131290f0c4e09a532a`.
The upstream integration tests, examples and benchmarks are omitted.
[Published package](https://crates.io/crates/pgp/0.21.0) ·
[Upstream source](https://github.com/rpgp/rpgp/tree/c2b192e52b2e7f99777196539ea79b37f1f9ff30)

The local change uses RustCrypto RSA 0.10.0 for OpenPGP encryption,
decryption, signing and signature verification. Key packets, fingerprints
and encrypted session-key packets retain their MPI encoding. The adapter
restores leading zero bytes to fit the modulus before RSA decryption or
signature verification. Private key import uses the modulus width for every
key component and supports the unbalanced factors allowed by OpenPGP.
RSA private operations use OS-backed blinding. Session-key decoding rejects
a missing algorithm byte. The backup reader authenticates decrypted data
before accepting it.

The rPGP release still depends on RSA 0.9.10. Its upstream migration also
upgrades the elliptic-curve providers. This update limits the provider
changes to RSA and the digest types used by its signature adapter.
The approved `cmov` exception covers SSH and OpenPGP RSA.
[RSA advisory](https://rustsec.org/advisories/RUSTSEC-2023-0071.html) ·
[Upstream migration](https://github.com/rpgp/rpgp/pull/573)
