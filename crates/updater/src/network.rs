//! Talking to the lamps, over UDP.

use std::fmt;
use std::io::{self, ErrorKind};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use ota::message::Message;
use ota::{LampInfo, MAX_DATAGRAM, PORT, Progress, Sender, Version};

use crate::{Result, explain};

/// Everyone on the local network.
const EVERYONE: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::BROADCAST), PORT);
/// Without an answer after this long, ask again. Longer than what the lamp
/// needs to check a signature or erase a piece of flash.
const RETRY: Duration = Duration::from_millis(700);
/// How long to wait for the lamps to say who they are.
const FIND_FOR: Duration = Duration::from_secs(3);
/// Without any news from the lamp for this long, give up.
const GIVE_UP: Duration = Duration::from_secs(30);

/// A lamp that answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FoundLamp {
    pub address: SocketAddr,
    pub info: LampInfo,
}

impl FoundLamp {
    pub fn version(&self) -> Version {
        Version::from_number(self.info.version)
    }
}

impl fmt::Display for FoundLamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The same serial number as in the Home app.
        write!(f, "Lampe ")?;
        for byte in self.info.id {
            write!(f, "{byte:02X}")?;
        }
        write!(f, " : version {}, {}", self.version(), self.address.ip())
    }
}

/// The connection to the lamps.
pub struct Lamps {
    v4: UdpSocket,
    v6: UdpSocket,
}

impl Lamps {
    pub fn new() -> Result<Self> {
        // Port 0: any free one, on this side.
        let v4 = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
        v4.set_broadcast(true)?;
        let v6 = UdpSocket::bind((Ipv6Addr::UNSPECIFIED, 0))?;
        Ok(Self { v4, v6 })
    }

    fn socket(&self, address: SocketAddr) -> &UdpSocket {
        if address.is_ipv4() {
            &self.v4
        } else {
            &self.v6
        }
    }

    /// Every lamp of the network that answers.
    pub fn find(&self) -> Result<Vec<FoundLamp>> {
        let mut lamps: Vec<FoundLamp> = Vec::new();
        self.hello(EVERYONE, FIND_FOR, |lamp| {
            if !lamps.contains(&lamp) {
                lamps.push(lamp);
            }
            false
        })?;
        Ok(lamps)
    }

    /// The lamp at this address, if it answers.
    pub fn ask(&self, address: SocketAddr) -> Result<Option<FoundLamp>> {
        let mut found = None;
        self.hello(address, FIND_FOR, |lamp| {
            found = Some(lamp);
            true
        })?;
        Ok(found)
    }

    /// Says hello again and again, and gives each answer to `on_lamp`, until
    /// it returns `true` or the time is up.
    fn hello(
        &self,
        address: SocketAddr,
        during: Duration,
        mut on_lamp: impl FnMut(FoundLamp) -> bool,
    ) -> Result<()> {
        let socket = self.socket(address);
        let mut buffer = [0; MAX_DATAGRAM];
        let hello = Message::Hello.encode(&mut buffer);
        let mut received = [0; MAX_DATAGRAM];
        let end = Instant::now() + during;
        while Instant::now() < end {
            send_packet(socket, hello, address)?;
            let retry = end.min(Instant::now() + RETRY);
            while let Some((len, from)) = receive_until(socket, &mut received, retry)? {
                if let Some(Message::Lamp(info)) = Message::decode(&received[..len])
                    && on_lamp(FoundLamp {
                        address: from,
                        info,
                    })
                {
                    return Ok(());
                }
            }
        }
        Ok(())
    }

    /// Sends the whole program; `on_progress` gets the number of bytes sent.
    pub fn send(
        &self,
        address: SocketAddr,
        sender: &mut Sender,
        mut on_progress: impl FnMut(usize),
    ) -> Result<()> {
        let socket = self.socket(address);
        let mut buffer = [0; MAX_DATAGRAM];
        let mut received = [0; MAX_DATAGRAM];
        let mut last_news = Instant::now();
        while let Some(packet) = sender.packet(&mut buffer) {
            if last_news.elapsed() > GIVE_UP {
                return Err(
                    "La lampe ne répond plus. Relance la commande : l'envoi reprendra où \
                     il s'est arrêté, si elle n'a pas redémarré."
                        .into(),
                );
            }
            send_packet(socket, packet, address)?;
            let retry = Instant::now() + RETRY;
            while let Some((len, from)) = receive_until(socket, &mut received, retry)? {
                if from != address {
                    continue;
                }
                match sender.receive(&received[..len]) {
                    Progress::Ignored => {}
                    Progress::Next | Progress::Done => {
                        last_news = Instant::now();
                        on_progress(sender.bytes_sent());
                        break;
                    }
                    Progress::Refused(reason) => {
                        return Err(format!("La lampe refuse : {}.", explain(reason)).into());
                    }
                }
            }
        }
        Ok(())
    }

    /// Waits for `lamp` to come back with `version`.
    pub fn wait_for_restart(
        &self,
        lamp: &FoundLamp,
        version: Version,
        timeout: Duration,
    ) -> Result<FoundLamp> {
        let mut last = None;
        // Same address as before: routers give it back.
        self.hello(lamp.address, timeout, |answer| {
            // Someone else may have taken the address.
            if answer.info.id == lamp.info.id {
                last = Some(answer);
            }
            // Until it restarts, the lamp still answers with the old version.
            last.is_some_and(|last| last.version() == version)
        })?;
        match last {
            Some(last) if last.version() == version => Ok(last),
            Some(last) => Err(format!(
                "La lampe répond, mais toujours en version {} : l'autre ne marche pas.",
                last.version()
            )
            .into()),
            None => Err(
                "La lampe ne répond pas. Si la nouvelle version ne marche pas, elle revient \
                 seule à la précédente en 2 à 3 minutes : essaie ensuite \
                 `cargo run -p updater -- find`."
                    .into(),
            ),
        }
    }
}

/// Sends a packet. When the lamp cannot be reached right now (it restarts,
/// for example), the packet is just lost: we send it again anyway.
fn send_packet(socket: &UdpSocket, packet: &[u8], to: SocketAddr) -> Result<()> {
    match socket.send_to(packet, to) {
        Ok(_) => Ok(()),
        Err(err) if is_unreachable(&err) => Ok(()),
        Err(err) => Err(err.into()),
    }
}

fn is_unreachable(err: &io::Error) -> bool {
    /// "Host is down", on macOS: `ErrorKind` has no name for it.
    const EHOSTDOWN: i32 = 64;
    matches!(
        err.kind(),
        ErrorKind::HostUnreachable | ErrorKind::NetworkUnreachable | ErrorKind::ConnectionRefused
    ) || err.raw_os_error() == Some(EHOSTDOWN)
}

/// The next packet, or `None` once it is `end`.
fn receive_until(
    socket: &UdpSocket,
    buffer: &mut [u8],
    end: Instant,
) -> Result<Option<(usize, SocketAddr)>> {
    loop {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Ok(None);
        }
        socket.set_read_timeout(Some(left))?;
        match socket.recv_from(buffer) {
            Ok(received) => return Ok(Some(received)),
            // Time is up (which of the two depends on the system), or a
            // signal: look at the clock again.
            Err(err)
                if matches!(
                    err.kind(),
                    ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
                ) => {}
            Err(err) => return Err(err.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::thread;

    use ota::{Offer, Receiver, SigningKey, Slot};

    use super::*;

    const ID: [u8; 6] = [1, 2, 3, 4, 5, 6];
    const OLD: u32 = 1;
    const NEW: u32 = 2;

    /// The lamp's flash, in memory.
    #[derive(Default)]
    struct Memory(Vec<u8>);

    impl Slot for &mut Memory {
        type Error = ();

        fn capacity(&self) -> u32 {
            1_000_000
        }

        fn write(&mut self, offset: u32, data: &[u8]) -> std::result::Result<(), ()> {
            assert_eq!(self.0.len(), offset as usize);
            self.0.extend_from_slice(data);
            Ok(())
        }

        fn activate(&mut self) -> std::result::Result<(), ()> {
            Ok(())
        }
    }

    fn key() -> SigningKey {
        SigningKey::from_slice(&[7; 32]).unwrap()
    }

    /// A pretend lamp on this computer: loses one packet in ten, "restarts"
    /// once updated, then answers with `after` until told to stop. Like the
    /// real one, it first says hello once more with the old version. Returns
    /// what it received.
    fn pretend_lamp(socket: UdpSocket, after: u32) -> Vec<u8> {
        let info = |version| LampInfo { id: ID, version };
        let mut memory = Memory::default();
        let mut receiver = Receiver::new(&mut memory, *key().verifying_key(), info(OLD));
        let mut buffer = [0; MAX_DATAGRAM];
        let mut packets = 0;
        let mut restarted = false;
        loop {
            let (len, from) = socket.recv_from(&mut buffer).unwrap();
            if &buffer[..len] == b"stop" {
                break;
            }
            packets += 1;
            if packets % 10 == 0 {
                continue;
            }
            let hello = Message::decode(&buffer[..len]) == Some(Message::Hello);
            let answer = if hello && restarted {
                Some(Message::Lamp(info(after)))
            } else {
                restarted = hello && receiver.is_done();
                receiver.receive(&buffer[..len])
            };
            if let Some(answer) = answer {
                let mut out = [0; MAX_DATAGRAM];
                socket.send_to(answer.encode(&mut out), from).unwrap();
            }
        }
        memory.0
    }

    /// Runs `test` with a pretend lamp; returns what the lamp received.
    fn with_lamp(after: u32, test: impl FnOnce(&Lamps, SocketAddr)) -> Vec<u8> {
        let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let address = socket.local_addr().unwrap();
        let lamp = thread::spawn(move || pretend_lamp(socket, after));
        let lamps = Lamps::new().unwrap();
        test(&lamps, address);
        lamps.v4.send_to(b"stop", address).unwrap();
        lamp.join().unwrap()
    }

    #[test]
    fn a_whole_update_over_a_real_connection() {
        let image: Vec<u8> = (0..30_000u32).map(|i| (i / 7) as u8).collect();
        let received = with_lamp(NEW, |lamps, address| {
            let lamp = lamps.ask(address).unwrap().unwrap();
            assert_eq!(
                lamp.info,
                LampInfo {
                    id: ID,
                    version: OLD
                }
            );

            let offer = Offer::new(NEW, &image).unwrap().sign(&key());
            let mut sender = Sender::new(offer, &image).unwrap();
            let mut progress = Vec::new();
            lamps
                .send(address, &mut sender, |sent| progress.push(sent))
                .unwrap();
            assert!(progress.is_sorted());
            assert_eq!(progress.last(), Some(&image.len()));

            let new = Version::from_number(NEW);
            let lamp = lamps.wait_for_restart(&lamp, new, FIND_FOR).unwrap();
            assert_eq!(lamp.version(), new);
        });
        assert_eq!(received, image);
    }

    #[test]
    fn a_lamp_that_goes_back_to_the_old_version_is_noticed() {
        with_lamp(OLD, |lamps, address| {
            let lamp = lamps.ask(address).unwrap().unwrap();
            let result = lamps.wait_for_restart(
                &lamp,
                Version::from_number(NEW),
                Duration::from_millis(300),
            );
            assert!(result.unwrap_err().to_string().contains("0.0.1"));
        });
    }

    #[test]
    fn a_refusal_stops_the_update() {
        with_lamp(NEW, |lamps, address| {
            let stranger = SigningKey::from_slice(&[8; 32]).unwrap();
            let offer = Offer::new(NEW, b"program").unwrap().sign(&stranger);
            let mut sender = Sender::new(offer, b"program").unwrap();
            let result = lamps.send(address, &mut sender, |_| {});
            assert!(result.unwrap_err().to_string().contains("refuse"));
        });
    }

    #[test]
    fn nobody_at_this_address() {
        // A port nobody listens on: opened, then closed at once.
        let address = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))
            .unwrap()
            .local_addr()
            .unwrap();
        assert_eq!(Lamps::new().unwrap().ask(address).unwrap(), None);
    }
}
