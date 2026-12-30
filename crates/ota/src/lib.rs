//! Updates over Wi-Fi ("OTA", over the air): how the computer sends a new
//! program to the lamp, and how the lamp makes sure it comes from its owner
//! (ADR-0021).
//!
//! This crate knows neither the network nor the flash. It only decides what
//! to answer to each message received, which makes it testable on the
//! computer, bad Wi-Fi included:
//! - [`Sender`]: the computer's side;
//! - [`Receiver`]: the lamp's side, writing into a [`Slot`];
//! - [`Offer`]: what is sent first, signed: which program is coming;
//! - [`message`]: the bytes on the network.
//!
//! # How it goes
//!
//! ```text
//! computer                                  lamp
//!    | -- Offer (version, size, SHA-256,      |
//!    |           signature) ----------------> | checks the signature
//!    | <------------------------- Ack next=0  |
//!    | -- Block 0 --------------------------> | writes it
//!    | <------------------------- Ack next=1  |
//!    | -- Block 1 --------------------------> |
//!    |                 …                      |
//!    | -- last Block -----------------------> | checks the SHA-256
//!    | <--------------------------------- Done|
//! ```
//!
//! Before that, the computer can send a `Hello` to the whole network: each
//! lamp answers with its identity and its version.
//!
//! One block at a time: simple, and any message can be lost. Without an
//! answer the computer sends the same message again, and the lamp answers
//! again without writing twice.
//!
//! # What the signature protects
//!
//! The offer holds the SHA-256 of the program (its fingerprint), and the
//! owner's key signs the offer. Changing a single byte of the program changes
//! its SHA-256, and changing the SHA-256 breaks the signature. The program
//! itself is not secret: it travels in clear.
//!
//! Someone on the same network could still disturb an update (sending wrong
//! blocks makes the final check fail), but not install anything.

#![no_std]

pub mod message;
mod offer;
mod public_key;
mod receiver;
mod sender;
mod trial;
mod version;

pub use message::{BLOCK_SIZE, LampInfo, MAX_DATAGRAM, PORT, Refusal};
pub use offer::{Offer, SignedOffer};
pub use public_key::{PublicKeyText, parse_public_key};
pub use receiver::{Receiver, Slot};
pub use sender::{Progress, Sender};
pub use trial::{Mark, PROOF_MS, Startup, Trial};
pub use version::Version;

// The key types, so that users of this crate need not depend on `p256`.
pub use p256::ecdsa::{SigningKey, VerifyingKey};
