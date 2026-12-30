//! The computer's side of an update.

use crate::message::{BLOCK_SIZE, MAX_DATAGRAM, Message, Refusal};
use crate::offer::SignedOffer;

/// What an answer from the lamp changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    /// Nothing: an old or foreign packet. Keep waiting.
    Ignored,
    /// There is something new to send.
    Next,
    /// The lamp has the whole program.
    Done,
    /// The lamp said no: give up.
    Refused(Refusal),
}

/// What the lamp is expected to answer to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Offer,
    Block(u32),
    Done,
}

/// Sends an update: send [`Sender::packet`], give the answer to
/// [`Sender::receive`], and so on. Without an answer after a while, send
/// [`Sender::packet`] again: it only changes when the lamp answers.
pub struct Sender<'a> {
    signed: SignedOffer,
    image: &'a [u8],
    step: Step,
}

impl<'a> Sender<'a> {
    /// `image` must be the program that `signed` describes. `None` if its
    /// size is not the one announced.
    pub fn new(signed: SignedOffer, image: &'a [u8]) -> Option<Self> {
        if image.is_empty() || image.len() as u64 != u64::from(signed.offer.size) {
            return None;
        }
        Some(Self {
            signed,
            image,
            step: Step::Offer,
        })
    }

    /// The packet to send now, written into `buffer`. `None` once done.
    pub fn packet<'b>(&self, buffer: &'b mut [u8; MAX_DATAGRAM]) -> Option<&'b [u8]> {
        let message = match self.step {
            Step::Offer => Message::Offer(self.signed),
            Step::Block(index) => Message::Block {
                session: self.signed.offer.session(),
                index,
                // The program, cut in blocks: the `index`-th one.
                data: self.image.chunks(BLOCK_SIZE).nth(index as usize)?,
            },
            Step::Done => return None,
        };
        Some(message.encode(buffer))
    }

    /// Handles a packet from the lamp.
    pub fn receive(&mut self, packet: &[u8]) -> Progress {
        let ours = self.signed.offer.session();
        match Message::decode(packet) {
            Some(Message::Ack { session, next }) if session == ours => {
                let wanted = match self.step {
                    // The lamp may already have a part of it: go on from there.
                    Step::Offer => next < self.signed.offer.blocks(),
                    // An answer that brings nothing new is an old one, late.
                    Step::Block(sent) => next > sent && next < self.signed.offer.blocks(),
                    Step::Done => false,
                };
                if !wanted {
                    return Progress::Ignored;
                }
                self.step = Step::Block(next);
                Progress::Next
            }
            Some(Message::Done { session }) if session == ours => {
                self.step = Step::Done;
                Progress::Done
            }
            // The lamp forgot about us (it restarted): start over.
            Some(Message::Refused {
                session,
                reason: Refusal::UnknownSession,
            }) if session == ours => match self.step {
                Step::Block(_) => {
                    self.step = Step::Offer;
                    Progress::Next
                }
                Step::Offer | Step::Done => Progress::Ignored,
            },
            Some(Message::Refused { session, reason }) if session == ours => {
                Progress::Refused(reason)
            }
            _ => Progress::Ignored,
        }
    }

    /// How much of the program the lamp has, in bytes: for a progress bar.
    pub fn bytes_sent(&self) -> usize {
        match self.step {
            Step::Offer => 0,
            Step::Block(index) => index as usize * BLOCK_SIZE,
            Step::Done => self.image.len(),
        }
    }
}
