//! The lamp's side of an update.

use p256::ecdsa::VerifyingKey;
use sha2::{Digest, Sha256};

use crate::message::{BLOCK_SIZE, LampInfo, Message, Refusal};
use crate::offer::{Offer, SignedOffer};

/// Where the lamp writes the program it receives: the slot it is not running
/// from. A trait (like a PHP interface): the flash on the lamp, plain memory
/// in the tests.
pub trait Slot {
    type Error;

    /// The biggest program that fits, in bytes.
    fn capacity(&self) -> u32;

    /// Writes `data` at `offset`. Called in order, each block once, always
    /// [`BLOCK_SIZE`] bytes but for the last one. An update that starts over
    /// writes from offset 0 again: erasing the flash first is up to the slot.
    fn write(&mut self, offset: u32, data: &[u8]) -> Result<(), Self::Error>;

    /// Called once the whole program is there and checked: from now on, the
    /// lamp must start on it.
    fn activate(&mut self) -> Result<(), Self::Error>;
}

/// The update under way.
struct Transfer {
    /// Its signature was checked.
    offer: Offer,
    /// The next block to write: every one before it is.
    next: u32,
    /// The fingerprint of the blocks received so far.
    hasher: Sha256,
    done: bool,
}

/// Receives an update: give it each packet, send back its answer.
pub struct Receiver<S> {
    slot: S,
    /// The owner's public key: it checks signatures but cannot make any, so
    /// it doesn't matter who reads it in the lamp.
    owner: VerifyingKey,
    /// This lamp, and the version it runs.
    lamp: LampInfo,
    transfer: Option<Transfer>,
}

impl<S: Slot> Receiver<S> {
    pub fn new(slot: S, owner: VerifyingKey, lamp: LampInfo) -> Self {
        Self {
            slot,
            owner,
            lamp,
            transfer: None,
        }
    }

    /// Whether a whole program was received and checked: the lamp can restart
    /// on it.
    pub fn is_done(&self) -> bool {
        self.transfer.as_ref().is_some_and(|transfer| transfer.done)
    }

    /// Handles a packet; returns the answer to send back, if any. Packets
    /// that are not for us get none.
    pub fn receive(&mut self, packet: &[u8]) -> Option<Message<'static>> {
        match Message::decode(packet)? {
            Message::Hello => Some(Message::Lamp(self.lamp)),
            Message::Offer(signed) => Some(self.offer(signed)),
            Message::Block {
                session,
                index,
                data,
            } => self.block(session, index, data),
            // The lamp's own answers: not for the lamp.
            Message::Lamp(_)
            | Message::Ack { .. }
            | Message::Done { .. }
            | Message::Refused { .. } => None,
        }
    }

    fn offer(&mut self, signed: SignedOffer) -> Message<'static> {
        // The same offer again: our answer got lost, or the computer comes
        // back after a break. Go on from where we are.
        if let Some(transfer) = &self.transfer
            && transfer.offer == signed.offer
        {
            return transfer.status();
        }

        let session = signed.offer.session();
        let refuse = |reason| Message::Refused { session, reason };
        // The signature last: it is by far the longest check.
        if signed.offer.size == 0 || signed.offer.size > self.slot.capacity() {
            return refuse(Refusal::BadSize);
        }
        if signed.offer.version <= self.lamp.version {
            return refuse(Refusal::NotNewer);
        }
        if !signed.is_signed_by(&self.owner) {
            // An update under way goes on: a stranger must not stop it.
            return refuse(Refusal::BadSignature);
        }

        let transfer = Transfer {
            offer: signed.offer,
            next: 0,
            hasher: Sha256::new(),
            done: false,
        };
        // `insert` stores it and lends it back.
        self.transfer.insert(transfer).status()
    }

    fn block(&mut self, session: u32, index: u32, data: &[u8]) -> Option<Message<'static>> {
        let refuse = |reason| Some(Message::Refused { session, reason });
        let transfer = match &mut self.transfer {
            Some(transfer) if transfer.offer.session() == session => transfer,
            _ => return refuse(Refusal::UnknownSession),
        };
        // A block we have (our answer got lost) or one too far ahead: just
        // say which one we want. Also the case of any block once done.
        if index != transfer.next || transfer.done {
            return Some(transfer.status());
        }
        // Not the length this block must have: damaged, wait for a good one.
        if transfer.offer.block_len(index) != Some(data.len()) {
            return None;
        }

        if self.slot.write(index * BLOCK_SIZE as u32, data).is_err() {
            self.transfer = None;
            return refuse(Refusal::Storage);
        }
        transfer.hasher.update(data);
        transfer.next += 1;

        if transfer.next == transfer.offer.blocks() {
            // `finalize_reset` empties the hasher while giving its result:
            // `finalize` would consume it, and we only borrow it.
            let sha256: [u8; 32] = transfer.hasher.finalize_reset().into();
            if sha256 != transfer.offer.sha256 {
                self.transfer = None;
                return refuse(Refusal::BadDigest);
            }
            if self.slot.activate().is_err() {
                self.transfer = None;
                return refuse(Refusal::Storage);
            }
            transfer.done = true;
        }
        Some(transfer.status())
    }
}

impl Transfer {
    /// Where we are, for the computer.
    fn status(&self) -> Message<'static> {
        let session = self.offer.session();
        if self.done {
            Message::Done { session }
        } else {
            Message::Ack {
                session,
                next: self.next,
            }
        }
    }
}
