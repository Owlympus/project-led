//! Whole updates, from the computer to the lamp, over a network that behaves
//! more or less well.

use std::collections::VecDeque;

use ota::message::Message;
use ota::{
    BLOCK_SIZE, LampInfo, MAX_DATAGRAM, Offer, Progress, Receiver, Refusal, Sender, SignedOffer,
    SigningKey, Slot,
};

/// The version the lamp runs in these tests, and the one it is sent.
const RUNNING: u32 = 41;
const NEWER: u32 = 42;
const LAMP_ID: [u8; 6] = [1, 2, 3, 4, 5, 6];

/// A slot in plain memory instead of the flash.
struct Memory {
    bytes: Vec<u8>,
    capacity: u32,
    /// Fails from this offset on, like a worn-out flash.
    broken_from: u32,
    /// Whether the lamp will start on it.
    active: bool,
    can_activate: bool,
}

impl Slot for &mut Memory {
    type Error = ();

    fn capacity(&self) -> u32 {
        self.capacity
    }

    fn write(&mut self, offset: u32, data: &[u8]) -> Result<(), ()> {
        if offset >= self.broken_from {
            return Err(());
        }
        // Offset 0: an update starts, or starts over.
        self.bytes.truncate(offset as usize);
        assert_eq!(self.bytes.len(), offset as usize, "written in order");
        self.bytes.extend_from_slice(data);
        Ok(())
    }

    fn activate(&mut self) -> Result<(), ()> {
        assert!(!self.active, "only once");
        self.active = self.can_activate;
        if self.active { Ok(()) } else { Err(()) }
    }
}

fn memory() -> Memory {
    Memory {
        bytes: Vec::new(),
        capacity: 100_000,
        broken_from: u32::MAX,
        active: false,
        can_activate: true,
    }
}

/// A key just for the tests. The real one never goes into the repository.
fn owner() -> SigningKey {
    SigningKey::from_slice(&[7; 32]).unwrap()
}

/// A made-up program of `len` bytes.
fn program(len: usize) -> Vec<u8> {
    (0..len).map(|i| (i * 31 + i / 251) as u8).collect()
}

fn signed(version: u32, image: &[u8]) -> SignedOffer {
    Offer::new(version, image).unwrap().sign(&owner())
}

fn receiver(memory: &mut Memory) -> Receiver<&mut Memory> {
    let lamp = LampInfo {
        id: LAMP_ID,
        version: RUNNING,
    };
    Receiver::new(memory, *owner().verifying_key(), lamp)
}

/// The sender's current packet.
fn packet(sender: &Sender) -> Vec<u8> {
    let mut buffer = [0; MAX_DATAGRAM];
    sender.packet(&mut buffer).unwrap().to_vec()
}

fn encode(message: Message) -> Vec<u8> {
    message.encode(&mut [0; MAX_DATAGRAM]).to_vec()
}

/// Sends the current packet, over a perfect network.
fn step(sender: &mut Sender, receiver: &mut Receiver<&mut Memory>) -> Progress {
    let answer = receiver.receive(&packet(sender)).unwrap();
    sender.receive(&encode(answer))
}

/// Steps until the end; returns how it ended.
fn finish(sender: &mut Sender, receiver: &mut Receiver<&mut Memory>) -> Progress {
    loop {
        match step(sender, receiver) {
            Progress::Next => {}
            end => return end,
        }
    }
}

#[test]
fn a_program_arrives_whole_whatever_its_size() {
    for len in [
        1,
        BLOCK_SIZE - 1,
        BLOCK_SIZE,
        BLOCK_SIZE + 1,
        10 * BLOCK_SIZE + 17,
    ] {
        let image = program(len);
        let mut memory = memory();
        let mut receiver = receiver(&mut memory);
        let mut sender = Sender::new(signed(NEWER, &image), &image).unwrap();

        assert_eq!(finish(&mut sender, &mut receiver), Progress::Done);
        assert!(receiver.is_done());
        assert_eq!(sender.bytes_sent(), len);
        assert_eq!(memory.bytes, image, "{len} bytes");
        assert!(memory.active);
    }
}

/// A small "random" generator, always giving the same series for a seed: a
/// test that fails can be run again identically.
struct Random(u32);

impl Random {
    /// True about once in `n`.
    fn one_in(&mut self, n: u32) -> bool {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0.is_multiple_of(n)
    }
}

/// One direction of a bad network: packets get lost, sent twice, damaged or
/// late.
fn send_badly(random: &mut Random, network: &mut VecDeque<Vec<u8>>, mut packet: Vec<u8>) {
    if random.one_in(4) {
        return;
    }
    if random.one_in(10) {
        // UDP drops damaged packets by itself: here, one cut short.
        packet.truncate(packet.len() / 2);
    }
    if random.one_in(5) {
        network.push_back(packet.clone());
    }
    if random.one_in(5) {
        network.push_front(packet);
    } else {
        network.push_back(packet);
    }
}

#[test]
fn a_program_gets_through_a_bad_network() {
    let image = program(30 * BLOCK_SIZE + 5);
    for seed in 1..=50 {
        let mut random = Random(seed);
        let mut memory = memory();
        let mut receiver = receiver(&mut memory);
        let mut sender = Sender::new(signed(NEWER, &image), &image).unwrap();
        let (mut to_lamp, mut to_computer) = (VecDeque::new(), VecDeque::new());

        let mut rounds = 0;
        'update: loop {
            rounds += 1;
            assert!(rounds < 2_000, "seed {seed}: stuck");
            // Each round is one "no answer yet, send again".
            send_badly(&mut random, &mut to_lamp, packet(&sender));
            // Sometimes the network keeps a packet for the next round.
            while to_lamp.len() > usize::from(random.one_in(3)) {
                let packet = to_lamp.pop_front().unwrap();
                if let Some(answer) = receiver.receive(&packet) {
                    send_badly(&mut random, &mut to_computer, encode(answer));
                }
            }
            while let Some(answer) = to_computer.pop_front() {
                match sender.receive(&answer) {
                    Progress::Done => break 'update,
                    Progress::Refused(reason) => panic!("seed {seed}: {reason:?}"),
                    Progress::Next | Progress::Ignored => {}
                }
            }
        }
        assert!(receiver.is_done());
        assert_eq!(memory.bytes, image, "seed {seed}");
    }
}

#[test]
fn only_the_owner_can_send_a_program() {
    let image = program(3000);
    let stranger = SigningKey::from_slice(&[8; 32]).unwrap();
    let good = signed(NEWER, &image);

    let from_stranger = Offer::new(NEWER, &image).unwrap().sign(&stranger);
    let mut tampered = [good; 4];
    tampered[0].offer.sha256[31] ^= 1; // another program
    tampered[1].offer.version += 1; // an old update passed off as newer
    tampered[2].offer.size -= 1;
    tampered[3].signature = [0; 64]; // not even a possible signature

    for offer in tampered.into_iter().chain([from_stranger]) {
        let mut memory = memory();
        let answer = receiver(&mut memory).receive(&encode(Message::Offer(offer)));
        assert!(
            matches!(
                answer,
                Some(Message::Refused {
                    reason: Refusal::BadSignature,
                    ..
                })
            ),
            "{answer:?}"
        );
        assert!(memory.bytes.is_empty(), "nothing written");
    }
}

#[test]
fn an_old_version_is_refused() {
    let image = program(3000);
    for version in [0, RUNNING - 1, RUNNING] {
        let mut memory = memory();
        let mut receiver = receiver(&mut memory);
        let mut sender = Sender::new(signed(version, &image), &image).unwrap();
        assert_eq!(
            step(&mut sender, &mut receiver),
            Progress::Refused(Refusal::NotNewer)
        );
    }
}

#[test]
fn a_program_too_big_is_refused() {
    let image = program(3000);
    for (capacity, expected) in [
        (3000, Progress::Next),
        (2999, Progress::Refused(Refusal::BadSize)),
    ] {
        let mut memory = memory();
        memory.capacity = capacity;
        let mut receiver = receiver(&mut memory);
        let mut sender = Sender::new(signed(NEWER, &image), &image).unwrap();
        assert_eq!(step(&mut sender, &mut receiver), expected);
    }
}

#[test]
fn the_wrong_program_is_never_accepted() {
    // The right offer, but one byte of the program changed on the way.
    let image = program(3000);
    let mut changed = image.clone();
    changed[1500] ^= 1;
    let mut memory = memory();
    let mut receiver = receiver(&mut memory);
    let mut sender = Sender::new(signed(NEWER, &image), &changed).unwrap();

    assert_eq!(
        finish(&mut sender, &mut receiver),
        Progress::Refused(Refusal::BadDigest)
    );
    assert!(!receiver.is_done());

    // The lamp is ready for another try, with the right one.
    let mut sender = Sender::new(signed(NEWER, &image), &image).unwrap();
    assert_eq!(finish(&mut sender, &mut receiver), Progress::Done);
    assert_eq!(memory.bytes, image);
}

#[test]
fn an_interrupted_update_goes_on_from_where_it_stopped() {
    let image = program(10 * BLOCK_SIZE);
    let mut memory = memory();
    let mut receiver = receiver(&mut memory);
    let mut first = Sender::new(signed(NEWER, &image), &image).unwrap();
    for _ in 0..5 {
        step(&mut first, &mut receiver);
    }

    // The command is stopped on the computer, then run again.
    let mut second = Sender::new(signed(NEWER, &image), &image).unwrap();
    assert_eq!(step(&mut second, &mut receiver), Progress::Next);
    assert_eq!(second.bytes_sent(), 4 * BLOCK_SIZE, "the offer, 4 blocks");
    assert_eq!(finish(&mut second, &mut receiver), Progress::Done);
    assert_eq!(memory.bytes, image);
}

#[test]
fn a_lamp_that_restarts_gets_the_update_again() {
    let image = program(10 * BLOCK_SIZE);
    let mut memory = memory();
    let mut sender = Sender::new(signed(NEWER, &image), &image).unwrap();
    let mut before = receiver(&mut memory);
    for _ in 0..5 {
        step(&mut sender, &mut before);
    }

    let mut after = receiver(&mut memory);
    assert_eq!(finish(&mut sender, &mut after), Progress::Done);
    assert_eq!(memory.bytes, image);
}

#[test]
fn a_stranger_cannot_stop_an_update() {
    let image = program(10 * BLOCK_SIZE);
    let mut memory = memory();
    let mut receiver = receiver(&mut memory);
    let mut sender = Sender::new(signed(NEWER, &image), &image).unwrap();
    for _ in 0..5 {
        step(&mut sender, &mut receiver);
    }

    let stranger = SigningKey::from_slice(&[8; 32]).unwrap();
    let other = program(500);
    let offer = Offer::new(99, &other).unwrap().sign(&stranger);
    receiver.receive(&encode(Message::Offer(offer)));
    receiver.receive(b"noise");

    assert_eq!(finish(&mut sender, &mut receiver), Progress::Done);
    assert_eq!(memory.bytes, image);
}

#[test]
fn a_late_answer_does_not_send_the_computer_back() {
    let image = program(10 * BLOCK_SIZE);
    let mut memory = memory();
    let mut receiver = receiver(&mut memory);
    let mut sender = Sender::new(signed(NEWER, &image), &image).unwrap();

    let old = encode(receiver.receive(&packet(&sender)).unwrap());
    assert_eq!(sender.receive(&old), Progress::Next);
    for _ in 0..3 {
        step(&mut sender, &mut receiver);
    }
    assert_eq!(sender.receive(&old), Progress::Ignored);
    assert_eq!(sender.bytes_sent(), 3 * BLOCK_SIZE);
}

#[test]
fn a_flash_error_stops_the_update() {
    let image = program(10 * BLOCK_SIZE);
    let mut memory = memory();
    memory.broken_from = 3 * BLOCK_SIZE as u32;
    let mut receiver = receiver(&mut memory);
    let mut sender = Sender::new(signed(NEWER, &image), &image).unwrap();
    assert_eq!(
        finish(&mut sender, &mut receiver),
        Progress::Refused(Refusal::Storage)
    );
    assert!(!receiver.is_done());
}

#[test]
fn the_wrong_program_is_never_activated() {
    let image = program(3000);
    let mut changed = image.clone();
    changed[2999] ^= 1;
    let mut memory = memory();
    let mut sender = Sender::new(signed(NEWER, &image), &changed).unwrap();
    finish(&mut sender, &mut receiver(&mut memory));
    assert!(!memory.active);
}

#[test]
fn a_program_that_cannot_be_activated_is_not_done() {
    let image = program(3000);
    let mut memory = memory();
    memory.can_activate = false;
    let mut receiver = receiver(&mut memory);
    let mut sender = Sender::new(signed(NEWER, &image), &image).unwrap();
    assert_eq!(
        finish(&mut sender, &mut receiver),
        Progress::Refused(Refusal::Storage)
    );
    assert!(!receiver.is_done());
}

#[test]
fn a_lamp_says_who_it_is() {
    let mut memory = memory();
    let answer = receiver(&mut memory).receive(&encode(Message::Hello));
    assert_eq!(
        answer,
        Some(Message::Lamp(LampInfo {
            id: LAMP_ID,
            version: RUNNING
        }))
    );
}

#[test]
fn the_sender_wants_the_program_announced() {
    let image = program(3000);
    let offer = signed(NEWER, &image);
    assert!(Sender::new(offer, &image[..2999]).is_none());
    assert!(Offer::new(NEWER, &[]).is_none(), "an empty program");
}
