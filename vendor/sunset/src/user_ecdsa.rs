//! Portable RustCrypto user signatures for the NIST curves used by RFC 5656.

use p256::ecdsa::signature::hazmat::{PrehashSigner as _, RandomizedPrehashSigner as _};
use p256::elliptic_curve::sec1::ToSec1Point as _;
use pkcs8::der::Decode as _;
use sec1::EcPrivateKey;
use sha2::Digest as _;
use zeroize::Zeroizing;

use crate::error::{Error, Result};
use crate::packets::{ECDSAPubKey, ECDSASig, PubKey, Signature};
use crate::sign::SigType;
use crate::sshwire::{self, BinString, Blob, Mpint, SSHEncode, SSHSink, WireResult};

const P256_OID: pkcs8::ObjectIdentifier =
    pkcs8::ObjectIdentifier::new_unwrap("1.2.840.10045.3.1.7");
const P384_OID: pkcs8::ObjectIdentifier = pkcs8::ObjectIdentifier::new_unwrap("1.3.132.0.34");
const P521_OID: pkcs8::ObjectIdentifier = pkcs8::ObjectIdentifier::new_unwrap("1.3.132.0.35");
const EC_PUBLIC_KEY_OID: pkcs8::ObjectIdentifier =
    pkcs8::ObjectIdentifier::new_unwrap("1.2.840.10045.2.1");

#[derive(Clone, Copy)]
pub enum EcdsaCurve {
    NistP256,
    NistP384,
    NistP521,
}

impl EcdsaCurve {
    pub(crate) fn sig_type(self) -> SigType {
        match self {
            Self::NistP256 => SigType::ECDSA256,
            Self::NistP384 => SigType::ECDSA384,
            Self::NistP521 => SigType::ECDSA521,
        }
    }

    fn from_oid(oid: pkcs8::ObjectIdentifier) -> Result<Self> {
        match oid {
            P256_OID => Ok(Self::NistP256),
            P384_OID => Ok(Self::NistP384),
            P521_OID => Ok(Self::NistP521),
            _ => Err(Error::BadKey),
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
enum Secret {
    P256(p256::SecretKey),
    P384(p384::SecretKey),
    P521(p521::SecretKey),
}

#[derive(Clone, PartialEq)]
pub struct EcdsaUserKey {
    secret: Secret,
    public: PubKey<'static>,
}

impl Eq for EcdsaUserKey {}

macro_rules! with_public_point {
    ($curve:ident, $kind:ident, $pubkey:ident, $secret:expr, $expected:expr) => {{
        let secret = $secret;
        let public = secret.public_key();
        for encoded in $expected.into_iter().flatten() {
            let included =
                $curve::PublicKey::from_sec1_bytes(encoded).map_err(|_| Error::BadKey)?;
            if included != public {
                return Err(Error::BadKey);
            }
        }
        let encoded = public.to_sec1_point(false);
        let point = heapless::Vec::from_slice(encoded.as_bytes()).map_err(|_| Error::BadKey)?;
        Ok(Self {
            secret: Secret::$kind(secret),
            public: PubKey::$pubkey(ECDSAPubKey { point }),
        })
    }};
}

impl EcdsaUserKey {
    pub(crate) fn from_scalar(
        curve: EcdsaCurve,
        scalar: &[u8],
        public: [Option<&[u8]>; 2],
    ) -> Result<Self> {
        match curve {
            EcdsaCurve::NistP256 => with_public_point!(
                p256,
                P256,
                ECDSA256,
                p256::SecretKey::from_slice(scalar).map_err(|_| Error::BadKey)?,
                public
            ),
            EcdsaCurve::NistP384 => with_public_point!(
                p384,
                P384,
                ECDSA384,
                p384::SecretKey::from_slice(scalar).map_err(|_| Error::BadKey)?,
                public
            ),
            EcdsaCurve::NistP521 => with_public_point!(
                p521,
                P521,
                ECDSA521,
                p521::SecretKey::from_slice(scalar).map_err(|_| Error::BadKey)?,
                public
            ),
        }
    }

    pub(crate) fn from_pkcs8(info: pkcs8::PrivateKeyInfo<'_>) -> Result<Self> {
        if info.algorithm.oid != EC_PUBLIC_KEY_OID {
            return Err(Error::BadKey);
        }
        let oid = info.algorithm.parameters_oid().map_err(|_| Error::BadKey)?;
        let curve = EcdsaCurve::from_oid(oid)?;
        let key = EcPrivateKey::from_der(info.private_key).map_err(|_| Error::BadKey)?;
        if key
            .parameters
            .is_some_and(|params| params.named_curve() != Some(oid))
        {
            return Err(Error::BadKey);
        }
        Self::from_scalar(curve, key.private_key, [key.public_key, info.public_key])
    }

    pub(crate) fn from_sec1(der: &[u8]) -> Result<Self> {
        let key = EcPrivateKey::from_der(der).map_err(|_| Error::BadKey)?;
        let oid = key
            .parameters
            .and_then(|params| params.named_curve())
            .ok_or(Error::BadKey)?;
        let curve = EcdsaCurve::from_oid(oid)?;
        Self::from_scalar(curve, key.private_key, [key.public_key, None])
    }

    pub(crate) fn pubkey(&self) -> PubKey<'static> {
        self.public.clone()
    }

    pub(crate) fn curve(&self) -> EcdsaCurve {
        match self.secret {
            Secret::P256(_) => EcdsaCurve::NistP256,
            Secret::P384(_) => EcdsaCurve::NistP384,
            Secret::P521(_) => EcdsaCurve::NistP521,
        }
    }

    pub(crate) fn sign(&self, message: &impl SSHEncode) -> Result<EcdsaUserSignature> {
        let curve = self.curve();
        match &self.secret {
            Secret::P256(key) => {
                let key = p256::ecdsa::SigningKey::from(key);
                let mut digest = sha2::Sha256::new();
                sshwire::hash_ser(&mut digest, message)?;
                let signature: p256::ecdsa::Signature = key
                    .sign_prehash(&digest.finalize())
                    .map_err(|_| Error::BadSig)?;
                let (r, s) = signature.split_bytes();
                EcdsaUserSignature::new(curve, &r, &s)
            }
            Secret::P384(key) => {
                let key = p384::ecdsa::SigningKey::from(key);
                let mut digest = sha2::Sha384::new();
                sshwire::hash_ser(&mut digest, message)?;
                let signature: p384::ecdsa::Signature = key
                    .sign_prehash(&digest.finalize())
                    .map_err(|_| Error::BadSig)?;
                let (r, s) = signature.split_bytes();
                EcdsaUserSignature::new(curve, &r, &s)
            }
            Secret::P521(key) => {
                let mut digest = sha2::Sha512::new();
                sshwire::hash_ser(&mut digest, message)?;
                let key = p521::ecdsa::SigningKey::from(key);
                let signature: p521::ecdsa::Signature = key
                    .sign_prehash_with_rng(&mut getrandom::SysRng, &digest.finalize())
                    .map_err(|_| Error::BadSig)?;
                let (r, s) = signature.split_bytes();
                EcdsaUserSignature::new(curve, &r, &s)
            }
        }
    }

    pub(crate) fn encode(&self, output: &mut dyn SSHSink) -> WireResult<()> {
        self.curve().sig_type().algorithm_name().enc(output)?;
        match &self.secret {
            Secret::P256(key) => BinString(&Zeroizing::new(key.to_bytes())[..]).enc(output),
            Secret::P384(key) => BinString(&Zeroizing::new(key.to_bytes())[..]).enc(output),
            Secret::P521(key) => BinString(&Zeroizing::new(key.to_bytes())[..]).enc(output),
        }
    }
}

pub struct EcdsaUserSignature {
    curve: EcdsaCurve,
    r: heapless::Vec<u8, 66>,
    s: heapless::Vec<u8, 66>,
}

impl EcdsaUserSignature {
    fn new(curve: EcdsaCurve, r: &[u8], s: &[u8]) -> Result<Self> {
        let size = match curve {
            EcdsaCurve::NistP256 => 32,
            EcdsaCurve::NistP384 => 48,
            EcdsaCurve::NistP521 => 66,
        };
        if r.len() > size || s.len() > size {
            return Err(Error::BadSig);
        }
        Ok(Self {
            curve,
            r: heapless::Vec::from_slice(r).map_err(|_| Error::BadSig)?,
            s: heapless::Vec::from_slice(s).map_err(|_| Error::BadSig)?,
        })
    }

    pub(crate) fn from_wire(curve: EcdsaCurve, signature: ECDSASig<'_>) -> Result<Self> {
        Self::new(curve, signature.r.as_ref(), signature.s.as_ref())
    }

    pub(crate) fn as_wire(&self) -> Signature<'_> {
        let signature = Blob(ECDSASig {
            r: Mpint::new(&self.r),
            s: Mpint::new(&self.s),
        });
        match self.curve {
            EcdsaCurve::NistP256 => Signature::ECDSA256(signature),
            EcdsaCurve::NistP384 => Signature::ECDSA384(signature),
            EcdsaCurve::NistP521 => Signature::ECDSA521(signature),
        }
    }
}
