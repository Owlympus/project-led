//! The messages between the computer and the lamp, as bytes.
//!
//! Each one fits in a single network packet (UDP) and starts with the same
//! 6 bytes: `LEDU`, the version of this protocol, and the kind of message.
//! Numbers are big-endian (most significant byte first), as usual on
//! networks.

use crate::offer::{OFFER_LEN, Offer, SIGNATURE_LEN, SignedOffer};

/// How much of the program each block carries (the last one may be shorter).
/// A quarter of a flash sector, and a packet small enough never to be cut in
/// pieces on the way (IPv6 guarantees 1,280 bytes).
pub const BLOCK_SIZE: usize = 1024;

const MAGIC: &[u8; 4] = b"LEDU";
const PROTOCOL: u8 = 1;
const HEADER_LEN: usize = MAGIC.len() + 2;
/// Session and block number.
const BLOCK_HEADER_LEN: usize = 4 + 4;

/// The size of the longest message: a full block.
pub const MAX_DATAGRAM: usize = HEADER_LEN + BLOCK_HEADER_LEN + BLOCK_SIZE;

const OFFER: u8 = 1;
const BLOCK: u8 = 2;
const ACK: u8 = 3;
const DONE: u8 = 4;
const REFUSED: u8 = 5;
const HELLO: u8 = 6;
const LAMP: u8 = 7;

/// The network port (UDP) the lamp listens on.
pub const PORT: u16 = 42_424;

/// What a lamp says about itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LampInfo {
    /// The chip's MAC address, unique in the world: tells two lamps apart.
    pub id: [u8; 6],
    /// The version it runs (see [`crate::Version`]).
    pub version: u32,
}

/// Why the lamp says no.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Not signed with the owner's key.
    BadSignature,
    /// Not newer than the program the lamp runs.
    NotNewer,
    /// Empty, or too big for the lamp's flash.
    BadSize,
    /// The program received is not the one announced.
    BadDigest,
    /// The flash could not be written.
    Storage,
    /// A block of an update the lamp knows nothing about (it restarted, for
    /// example): the offer must be sent again.
    UnknownSession,
}

impl Refusal {
    const fn code(self) -> u8 {
        match self {
            Refusal::BadSignature => 1,
            Refusal::NotNewer => 2,
            Refusal::BadSize => 3,
            Refusal::BadDigest => 4,
            Refusal::Storage => 5,
            Refusal::UnknownSession => 6,
        }
    }

    const fn from_code(code: u8) -> Option<Self> {
        Some(match code {
            1 => Refusal::BadSignature,
            2 => Refusal::NotNewer,
            3 => Refusal::BadSize,
            4 => Refusal::BadDigest,
            5 => Refusal::Storage,
            6 => Refusal::UnknownSession,
            _ => return None,
        })
    }
}

/// A message. `'a`: a block does not copy its data, it points into the packet
/// received, so it cannot outlive it (the compiler checks).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message<'a> {
    /// Computer → everyone: which lamps are there?
    Hello,
    /// Lamp → computer: me.
    Lamp(LampInfo),
    /// Computer → lamp: here is what I want to send.
    Offer(SignedOffer),
    /// Computer → lamp: a piece of the program.
    Block {
        session: u32,
        index: u32,
        data: &'a [u8],
    },
    /// Lamp → computer: I have every block before `next`.
    Ack { session: u32, next: u32 },
    /// Lamp → computer: I have everything, and it is the right program.
    Done { session: u32 },
    /// Lamp → computer: no.
    Refused { session: u32, reason: Refusal },
}

impl<'a> Message<'a> {
    /// Writes the message at the start of `buffer`; returns the bytes to send.
    ///
    /// Panics if a block is longer than [`BLOCK_SIZE`].
    pub fn encode<'b>(&self, buffer: &'b mut [u8; MAX_DATAGRAM]) -> &'b [u8] {
        let kind = match self {
            Message::Hello => HELLO,
            Message::Lamp(_) => LAMP,
            Message::Offer(_) => OFFER,
            Message::Block { .. } => BLOCK,
            Message::Ack { .. } => ACK,
            Message::Done { .. } => DONE,
            Message::Refused { .. } => REFUSED,
        };
        let mut writer = Writer { buffer, len: 0 };
        writer.put(MAGIC);
        writer.put(&[PROTOCOL, kind]);
        match self {
            Message::Hello => {}
            Message::Lamp(lamp) => {
                writer.put(&lamp.id);
                writer.put(&lamp.version.to_be_bytes());
            }
            Message::Offer(signed) => {
                writer.put(&signed.offer.to_bytes());
                writer.put(&signed.signature);
            }
            Message::Block {
                session,
                index,
                data,
            } => {
                writer.put(&session.to_be_bytes());
                writer.put(&index.to_be_bytes());
                writer.put(data);
            }
            Message::Ack { session, next } => {
                writer.put(&session.to_be_bytes());
                writer.put(&next.to_be_bytes());
            }
            Message::Done { session } => writer.put(&session.to_be_bytes()),
            Message::Refused { session, reason } => {
                writer.put(&session.to_be_bytes());
                writer.put(&[reason.code()]);
            }
        }
        let Writer { buffer, len } = writer;
        &buffer[..len]
    }

    /// Reads a packet. `None` if it is not one of our messages, whole and
    /// with nothing after it: anyone can send anything to the lamp, so this
    /// must never panic.
    pub fn decode(packet: &'a [u8]) -> Option<Self> {
        // `split_first_chunk` cuts a fixed number of bytes off the front, or
        // gives `None` if there are not enough; `?` then returns that `None`.
        let (magic, rest) = packet.split_first_chunk::<4>()?;
        let ([protocol, kind], rest) = rest.split_first_chunk::<2>()?;
        if magic != MAGIC || *protocol != PROTOCOL {
            return None;
        }
        if *kind == HELLO {
            return rest.is_empty().then_some(Message::Hello);
        }
        if *kind == LAMP {
            let (id, version) = rest.split_first_chunk::<6>()?;
            return Some(Message::Lamp(LampInfo {
                id: *id,
                version: u32::from_be_bytes(version.try_into().ok()?),
            }));
        }
        if *kind == OFFER {
            let (offer, rest) = rest.split_first_chunk::<OFFER_LEN>()?;
            let signature: [u8; SIGNATURE_LEN] = rest.try_into().ok()?;
            return Some(Message::Offer(SignedOffer {
                offer: Offer::from_bytes(offer),
                signature,
            }));
        }

        // Every other message starts with the session.
        let (session, rest) = rest.split_first_chunk::<4>()?;
        let session = u32::from_be_bytes(*session);
        match *kind {
            BLOCK => {
                let (index, data) = rest.split_first_chunk::<4>()?;
                if data.is_empty() || data.len() > BLOCK_SIZE {
                    return None;
                }
                Some(Message::Block {
                    session,
                    index: u32::from_be_bytes(*index),
                    data,
                })
            }
            ACK => Some(Message::Ack {
                session,
                next: u32::from_be_bytes(rest.try_into().ok()?),
            }),
            DONE if rest.is_empty() => Some(Message::Done { session }),
            REFUSED => {
                let [code] = rest.try_into().ok()?;
                Some(Message::Refused {
                    session,
                    reason: Refusal::from_code(code)?,
                })
            }
            _ => None,
        }
    }
}

/// Adds bytes one after the other at the start of a buffer.
struct Writer<'b> {
    buffer: &'b mut [u8; MAX_DATAGRAM],
    len: usize,
}

impl Writer<'_> {
    fn put(&mut self, bytes: &[u8]) {
        let end = self.len + bytes.len();
        self.buffer[self.len..end].copy_from_slice(bytes);
        self.len = end;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIGNED: SignedOffer = SignedOffer {
        offer: Offer {
            version: 7,
            size: 2_000_000,
            sha256: [0xAB; 32],
        },
        signature: [0xCD; SIGNATURE_LEN],
    };
    const DATA: [u8; BLOCK_SIZE] = [0x5A; BLOCK_SIZE];

    /// One message of each kind.
    fn samples() -> [Message<'static>; 8] {
        [
            Message::Hello,
            Message::Lamp(LampInfo {
                id: [1, 2, 3, 4, 5, 6],
                version: 7,
            }),
            Message::Offer(SIGNED),
            Message::Block {
                session: 1,
                index: 2,
                data: &DATA,
            },
            Message::Block {
                session: 1,
                index: 3,
                data: &DATA[..1],
            },
            Message::Ack {
                session: 1,
                next: 4,
            },
            Message::Done { session: 1 },
            Message::Refused {
                session: 1,
                reason: Refusal::NotNewer,
            },
        ]
    }

    #[test]
    fn messages_survive_the_trip() {
        for message in samples() {
            let mut buffer = [0; MAX_DATAGRAM];
            assert_eq!(Message::decode(message.encode(&mut buffer)), Some(message));
        }
    }

    #[test]
    fn the_longest_message_fits_in_one_packet() {
        // 1,280 bytes guaranteed by IPv6, minus its header (40) and UDP's (8).
        const { assert!(MAX_DATAGRAM <= 1280 - 40 - 8) };
    }

    #[test]
    fn cut_messages_are_ignored() {
        for message in samples() {
            let mut buffer = [0; MAX_DATAGRAM];
            let packet = message.encode(&mut buffer);
            for len in 0..packet.len() {
                // A block cut short is still a block: its length is checked
                // by the receiver, which knows the size to expect.
                if !matches!(
                    Message::decode(&packet[..len]),
                    None | Some(Message::Block { .. })
                ) {
                    panic!("{message:?} cut at {len} was accepted");
                }
            }
        }
    }

    #[test]
    fn foreign_packets_are_ignored() {
        assert_eq!(Message::decode(b""), None);
        assert_eq!(Message::decode(b"hello, lamp!"), None);
        let mut buffer = [0; MAX_DATAGRAM];
        let len = Message::Done { session: 1 }.encode(&mut buffer).len();

        assert_eq!(Message::decode(&buffer[..len + 1]), None, "one byte more");
        for (position, what) in [(0, "magic"), (4, "protocol"), (5, "kind")] {
            let mut packet = buffer;
            packet[position] = 0xEE;
            assert_eq!(Message::decode(&packet[..len]), None, "{what}");
        }
    }

    #[test]
    fn every_refusal_has_its_own_code() {
        for code in 0..=u8::MAX {
            if let Some(reason) = Refusal::from_code(code) {
                assert_eq!(reason.code(), code);
            }
        }
        assert_eq!((0..=u8::MAX).filter_map(Refusal::from_code).count(), 6);
    }
}
