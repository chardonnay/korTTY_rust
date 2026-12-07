use rand::{CryptoRng, Rng};
use rsa::{
    rand_core::{TryCryptoRng, TryRng},
    sha2::{Sha224, Sha256, Sha384, Sha512},
    signature::digest::{const_oid::AssociatedOid, Digest},
    traits::{PrivateKeyParts, PublicKeyParts},
    BoxedUint, PrivateKey, PublicKey,
};
use rsa_md5::Md5;
use rsa_ripemd::Ripemd160;
use rsa_sha1::Sha1; // Only the OID is used. OpenPGP still hashes with sha1_checked.
use rsa_sha3::{Sha3_256, Sha3_512};
use zeroize::{ZeroizeOnDrop, Zeroizing};

use crate::{
    crypto::{hash::HashAlgorithm, Decryptor, Signer},
    errors::{format_err, unsupported_err, Error, Result},
    ser::Serialize,
    types::{Mpi, PkeskBytes, RsaPublicParams, SignatureBytes},
};

/// MAX_KEY_SIZE limits rsa key size while parsing public key packets
#[cfg(not(feature = "large-rsa"))]
pub(crate) const MAX_KEY_SIZE: usize = 8192;
#[cfg(feature = "large-rsa")]
pub(crate) const MAX_KEY_SIZE: usize = 16384;

/// The MAX_KEY_SIZE_GENERATE limit applies to generating a new SecretKey
const MAX_KEY_SIZE_GENERATE: usize = 4096;

/// Private Key for RSA.
#[derive(derive_more::Debug, ZeroizeOnDrop, Clone, PartialEq, Eq)]
#[cfg_attr(test, derive(proptest_derive::Arbitrary))]
pub struct SecretKey(
    #[debug("..")]
    #[cfg_attr(test, proptest(strategy = "tests::key_gen()"))]
    PrivateKey,
);

impl SecretKey {
    /// Generate an RSA `SecretKey`.
    ///
    /// Errors on unsupported `bit_size`s.
    pub fn generate<R: Rng + CryptoRng>(mut rng: R, bit_size: usize) -> Result<Self> {
        if bit_size > MAX_KEY_SIZE_GENERATE {
            log::warn!("rejecting SecretKey::generate for RSA key size: {bit_size}");
            return Err(Error::InvalidKeyLength);
        }

        let key = PrivateKey::new(&mut RsaRng(&mut rng), bit_size)?;

        Ok(SecretKey(key))
    }

    pub(crate) fn try_from_mpi(
        pub_params: &RsaPublicParams,
        d: Mpi,
        p: Mpi,
        q: Mpi,
        _u: Mpi,
    ) -> Result<Self> {
        // OpenPGP does not require balanced RSA factors. Decode all private
        // components at the public modulus width and apply the same policy to
        // every imported key.
        let bits = pub_params.key.n_bits_precision();
        let decode = |mpi: &Mpi| {
            BoxedUint::from_be_slice(mpi.as_ref(), bits)
                .map_err(|_| format_err!("RSA secret component exceeds modulus storage width"))
        };
        let secret_key = PrivateKey::from_components_with_wide_primes(
            pub_params.key.n().as_ref().clone(),
            pub_params.key.e().clone(),
            decode(&d)?,
            vec![decode(&p)?, decode(&q)?],
        )?;
        Ok(Self(secret_key))
    }

    /// Returns `d`, `p`, `q`, `u` as MPIs
    fn to_mpi(&self) -> (Mpi, Mpi, Mpi, Mpi) {
        let (d, p, q, u) = self.to_bytes();
        let d = Zeroizing::new(d);
        let p = Zeroizing::new(p);
        let q = Zeroizing::new(q);
        let u = Zeroizing::new(u);

        (
            Mpi::from_slice(&d),
            Mpi::from_slice(&p),
            Mpi::from_slice(&q),
            Mpi::from_slice(&u),
        )
    }

    /// Returns the modulus size in bytes.
    pub fn size(&self) -> usize {
        self.0.size()
    }

    /// Returns `d`, `p`, `q`, `u` in big endian
    pub fn to_bytes(&self) -> (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>) {
        let [p, q, ..] = self.0.primes() else {
            unreachable!("validated RSA private keys have at least two primes");
        };
        // OpenPGP stores p^(-1) mod q, the reverse of the PKCS#1 coefficient.
        let u = Zeroizing::new(p.invert_mod(q.as_nz_ref()).expect("validated RSA factors"));
        (
            self.0.d().to_be_bytes_trimmed_vartime().into_vec(),
            p.to_be_bytes_trimmed_vartime().into_vec(),
            q.to_be_bytes_trimmed_vartime().into_vec(),
            u.to_be_bytes_trimmed_vartime().into_vec(),
        )
    }
}

impl From<&SecretKey> for RsaPublicParams {
    fn from(value: &SecretKey) -> Self {
        RsaPublicParams {
            key: value.0.to_public_key(),
        }
    }
}

impl Serialize for SecretKey {
    fn to_writer<W: std::io::Write>(&self, writer: &mut W) -> Result<()> {
        let (d, p, q, u) = self.to_mpi();
        d.to_writer(writer)?;
        p.to_writer(writer)?;
        q.to_writer(writer)?;
        u.to_writer(writer)?;

        Ok(())
    }

    fn write_len(&self) -> usize {
        let mut sum = 0;
        let (d, p, q, u) = self.to_mpi();
        sum += d.write_len();
        sum += p.write_len();
        sum += q.write_len();
        sum += u.write_len();
        sum
    }
}

impl Decryptor for SecretKey {
    type EncryptionFields<'a> = &'a Mpi;

    /// RSA decryption using PKCS1v15 padding.
    fn decrypt(&self, mpi: Self::EncryptionFields<'_>) -> Result<Zeroizing<Vec<u8>>> {
        // OpenPGP encodes the ciphertext as an MPI, which omits leading zeroes.
        let ciphertext = pad_mpi(mpi.as_ref(), self.0.size());
        // The RSA provider uses blinding and implicit rejection. The enclosing
        // OpenPGP message must authenticate the decrypted data.
        let m = self.0.pkcs1v15_decrypt(&ciphertext)?;

        Ok(m.into())
    }
}

impl Signer for SecretKey {
    /// Sign using RSA, with PKCS1v15 padding.
    fn sign(&self, hash: HashAlgorithm, digest: &[u8]) -> Result<SignatureBytes> {
        let sig = match hash {
            HashAlgorithm::None => return Err(format_err!("none")),
            HashAlgorithm::Md5 => sign_int::<Md5>(&self.0, digest),
            HashAlgorithm::Ripemd160 => sign_int::<Ripemd160>(&self.0, digest),
            HashAlgorithm::Sha1 => sign_int::<Sha1>(&self.0, digest),
            HashAlgorithm::Sha224 => sign_int::<Sha224>(&self.0, digest),
            HashAlgorithm::Sha256 => sign_int::<Sha256>(&self.0, digest),
            HashAlgorithm::Sha384 => sign_int::<Sha384>(&self.0, digest),
            HashAlgorithm::Sha512 => sign_int::<Sha512>(&self.0, digest),
            HashAlgorithm::Sha3_256 => sign_int::<Sha3_256>(&self.0, digest),
            HashAlgorithm::Sha3_512 => sign_int::<Sha3_512>(&self.0, digest),
            HashAlgorithm::Private10 => unsupported_err!("Private10 should not be used"),
            HashAlgorithm::Other(o) => unsupported_err!("Hash algorithm {} is unsupported", o),
        }?;

        Ok(SignatureBytes::Mpis(vec![Mpi::from_slice(&sig)]))
    }
}

impl From<PrivateKey> for SecretKey {
    fn from(key: PrivateKey) -> Self {
        Self(key)
    }
}

/// RSA encryption using PKCS1v15 padding.
pub fn encrypt<R: CryptoRng + Rng>(
    mut rng: R,
    key: &PublicKey,
    plaintext: &[u8],
) -> Result<PkeskBytes> {
    let data = key.pkcs1v15_encrypt_with_rng(&mut RsaRng(&mut rng), plaintext)?;

    Ok(PkeskBytes::Rsa {
        mpi: Mpi::from_slice(&data[..]),
    })
}

fn verify_int<D: Digest + AssociatedOid>(
    key: &PublicKey,
    hashed: &[u8],
    signature: &[u8],
) -> Result<()> {
    Ok(key.pkcs1v15_verify_prehash::<D>(hashed, signature)?)
}

fn sign_int<D: Digest + AssociatedOid>(key: &PrivateKey, digest: &[u8]) -> Result<Vec<u8>> {
    Ok(key.pkcs1v15_sign_prehash::<D>(digest)?)
}

fn pad_mpi(bytes: &[u8], size: usize) -> std::borrow::Cow<'_, [u8]> {
    if bytes.len() < size {
        let mut padded = vec![0; size];
        padded[size - bytes.len()..].copy_from_slice(bytes);
        padded.into()
    } else {
        bytes.into()
    }
}

/// Verify a RSA, PKCS1v15 padded signature.
pub fn verify(key: &PublicKey, hash: HashAlgorithm, hashed: &[u8], signature: &[u8]) -> Result<()> {
    let signature = pad_mpi(signature, key.size());

    match hash {
        HashAlgorithm::None => Err(format_err!("none")),
        HashAlgorithm::Md5 => verify_int::<Md5>(key, hashed, &signature),
        HashAlgorithm::Ripemd160 => verify_int::<Ripemd160>(key, hashed, &signature),
        HashAlgorithm::Sha1 => verify_int::<Sha1>(key, hashed, &signature),
        HashAlgorithm::Sha224 => verify_int::<Sha224>(key, hashed, &signature),
        HashAlgorithm::Sha256 => verify_int::<Sha256>(key, hashed, &signature),
        HashAlgorithm::Sha384 => verify_int::<Sha384>(key, hashed, &signature),
        HashAlgorithm::Sha512 => verify_int::<Sha512>(key, hashed, &signature),
        HashAlgorithm::Sha3_256 => verify_int::<Sha3_256>(key, hashed, &signature),
        HashAlgorithm::Sha3_512 => verify_int::<Sha3_512>(key, hashed, &signature),
        HashAlgorithm::Private10 => unsupported_err!("Private10 should not be used"),
        HashAlgorithm::Other(o) => unsupported_err!("Hash algorithm {} is unsupported", o),
    }
}

// Preserve the rand 0.8 API used by OpenPGP callers while RSA uses rand_core 0.10.
pub(crate) struct RsaRng<'a, R>(pub(crate) &'a mut R);

impl<R: Rng + CryptoRng> TryRng for RsaRng<'_, R> {
    type Error = rand::Error;

    fn try_next_u32(&mut self) -> std::result::Result<u32, Self::Error> {
        let mut bytes = [0; 4];
        self.try_fill_bytes(&mut bytes)?;
        Ok(u32::from_le_bytes(bytes))
    }

    fn try_next_u64(&mut self) -> std::result::Result<u64, Self::Error> {
        let mut bytes = [0; 8];
        self.try_fill_bytes(&mut bytes)?;
        Ok(u64::from_le_bytes(bytes))
    }

    fn try_fill_bytes(&mut self, bytes: &mut [u8]) -> std::result::Result<(), Self::Error> {
        self.0.try_fill_bytes(bytes)
    }
}

impl<R: Rng + CryptoRng> TryCryptoRng for RsaRng<'_, R> {}

/// Mapping from RSA's digest provider to the OpenPGP signature algorithm ID.
pub trait RsaDigest: Digest + AssociatedOid {
    const HASH_ALGORITHM: HashAlgorithm;
}

macro_rules! rsa_digest {
    ($($digest:ty => $hash:ident),+ $(,)?) => {
        $(impl RsaDigest for $digest {
            const HASH_ALGORITHM: HashAlgorithm = HashAlgorithm::$hash;
        })+
    };
}

rsa_digest!(
    Md5 => Md5,
    Ripemd160 => Ripemd160,
    Sha1 => Sha1,
    Sha224 => Sha224,
    Sha256 => Sha256,
    Sha384 => Sha384,
    Sha512 => Sha512,
    Sha3_256 => Sha3_256,
    Sha3_512 => Sha3_512,
);

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use rand::SeedableRng;

    use super::*;

    prop_compose! {
        pub fn key_gen()(seed: u64) -> PrivateKey {
            let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(seed);
            PrivateKey::new(&mut RsaRng(&mut rng), 1024).unwrap()
        }
    }
}
