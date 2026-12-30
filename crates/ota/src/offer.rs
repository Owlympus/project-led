//! What the computer announces before sending a program, and its signature.

use p256::ecdsa::signature::{Signer, Verifier};
use p256::ecdsa::{Signature, SigningKey, VerifyingKey};
use sha2::{Digest, Sha256};

use crate::message::BLOCK_SIZE;

/// Signed along with the offer: a signature made with the same key for
/// anything else can never pass for an update.
const CONTEXT: &[u8] = b"project-led firmware update v1";

/// The size of an offer's fields as bytes: version, size, SHA-256.
pub(crate) const OFFER_LEN: usize = 4 + 4 + 32;
/// The size of a signature.
pub(crate) const SIGNATURE_LEN: usize = 64;

/// Describes the program to install.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Offer {
    /// Grows with each update. The lamp refuses anything that is not newer
    /// than what it runs: otherwise, someone who recorded an old update could
    /// send it again, to bring back a bug fixed since.
    pub version: u32,
    /// The size of the program, in bytes.
    pub size: u32,
    /// The program's fingerprint.
    pub sha256: [u8; 32],
}

impl Offer {
    /// Describes `image`. `None` if it is empty or over 4 GB.
    pub fn new(version: u32, image: &[u8]) -> Option<Self> {
        if image.is_empty() {
            return None;
        }
        Some(Self {
            version,
            // `try_from` checks that the number fits; `ok()?` turns "it
            // doesn't" into `None` and returns it.
            size: u32::try_from(image.len()).ok()?,
            sha256: Sha256::digest(image).into(),
        })
    }

    /// Signs the offer. Only for the computer: the secret key must never be
    /// in the lamp.
    pub fn sign(self, key: &SigningKey) -> SignedOffer {
        let signature: Signature = key.sign(&self.signed_bytes());
        SignedOffer {
            offer: self,
            signature: signature.to_bytes().into(),
        }
    }

    /// How many blocks the program takes (the last one may be shorter).
    pub(crate) fn blocks(&self) -> u32 {
        self.size.div_ceil(BLOCK_SIZE as u32)
    }

    /// The size of block `index`, or `None` past the last one.
    pub(crate) fn block_len(&self, index: u32) -> Option<usize> {
        if index >= self.blocks() {
            return None;
        }
        // No overflow: `index` is below the number of blocks.
        let left = self.size - index * BLOCK_SIZE as u32;
        Some((left as usize).min(BLOCK_SIZE))
    }

    /// Tells this update's messages from another's: the start of the SHA-256.
    pub(crate) fn session(&self) -> u32 {
        let [a, b, c, d, ..] = self.sha256;
        u32::from_be_bytes([a, b, c, d])
    }

    pub(crate) fn to_bytes(self) -> [u8; OFFER_LEN] {
        let mut bytes = [0; OFFER_LEN];
        bytes[..4].copy_from_slice(&self.version.to_be_bytes());
        bytes[4..8].copy_from_slice(&self.size.to_be_bytes());
        bytes[8..].copy_from_slice(&self.sha256);
        bytes
    }

    pub(crate) fn from_bytes(bytes: &[u8; OFFER_LEN]) -> Self {
        let mut sha256 = [0; 32];
        sha256.copy_from_slice(&bytes[8..]);
        Self {
            version: u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
            size: u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]),
            sha256,
        }
    }

    /// Exactly what the signature covers.
    fn signed_bytes(&self) -> [u8; CONTEXT.len() + OFFER_LEN] {
        let mut bytes = [0; CONTEXT.len() + OFFER_LEN];
        let (context, offer) = bytes.split_at_mut(CONTEXT.len());
        context.copy_from_slice(CONTEXT);
        offer.copy_from_slice(&self.to_bytes());
        bytes
    }
}

/// An offer and its signature, not checked yet: see
/// [`SignedOffer::is_signed_by`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SignedOffer {
    pub offer: Offer,
    pub signature: [u8; SIGNATURE_LEN],
}

impl SignedOffer {
    /// Whether the owner of `key` signed this very offer.
    pub fn is_signed_by(&self, key: &VerifyingKey) -> bool {
        // Some byte sequences are not even a possible signature.
        let Ok(signature) = Signature::from_slice(&self.signature) else {
            return false;
        };
        key.verify(&self.offer.signed_bytes(), &signature).is_ok()
    }
}
