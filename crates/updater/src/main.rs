//! Updates the lamps over Wi-Fi, from the computer (ADR-0021):
//!
//! ```bash
//! cargo run -p updater -- key              # once: creates the owner's key
//! cargo run -p updater -- find             # lists the lamps
//! cargo run -p updater -- send             # builds, signs and sends
//! cargo run -p updater -- send 192.168.1.20
//! cargo run -p updater -- crash-test       # sends a program that crashes
//! ```
//!
//! - [`keys`]: the owner's key, secret on this computer, public in the lamp;
//! - [`program`]: the firmware, as the bytes the lamp writes in its flash;
//! - [`network`]: finding the lamps and sending.

mod keys;
mod network;
mod program;

use std::error::Error;
use std::io::{Write, stdout};
use std::net::{IpAddr, SocketAddr};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use network::{FoundLamp, Lamps};
use ota::{Offer, PORT, PROOF_MS, Refusal, Sender, Version};
use program::Program;

/// Any error, with a message for the user: enough for a small command.
type Result<T> = std::result::Result<T, Box<dyn Error>>;

const USAGE: &str = "\
Mises à jour des lampes par Wi-Fi.

  updater key              crée la clé du propriétaire (une seule fois)
  updater find             liste les lampes du réseau
  updater send [adresse]   compile, signe et envoie le firmware
  updater crash-test       envoie un firmware qui plante exprès, pour vérifier que la
                           lampe revient seule à sa version actuelle";

/// How long the lamp may take to restart and join the Wi-Fi again.
const RESTART_TIMEOUT: Duration = Duration::from_secs(90);
/// How long the lamp tries a new program before it keeps it, and a margin.
const TRIAL: Duration = Duration::from_millis(PROOF_MS + 5_000);

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // A `Vec<String>` seen as a list of `&str`, to compare it with literals.
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args[..] {
        ["key"] => create_key(),
        ["find"] => find(),
        ["send"] => send(None),
        ["crash-test"] => crash_test(),
        ["send", address] => match address.parse() {
            Ok(address) => send(Some(address)),
            Err(_) => Err(format!("« {address} » n'est pas une adresse IP").into()),
        },
        _ => Err(USAGE.into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("{err}");
            ExitCode::FAILURE
        }
    }
}

fn create_key() -> Result<()> {
    let secret = keys::secret_path()?;
    keys::create(&secret, &keys::public_path())?;
    println!("Clé secrète : {}", secret.display());
    println!("  Elle reste sur cet ordinateur. Sans elle, plus de mise à jour par Wi-Fi :");
    println!("  gardes-en une copie en lieu sûr.");
    println!("Clé publique : {}", keys::public_path().display());
    println!("  Elle va dans le firmware, et peut être publiée.");
    println!("Il reste à flasher chaque lampe une fois par USB, pour qu'elle la connaisse.");
    Ok(())
}

fn find() -> Result<()> {
    let lamps = Lamps::new()?.find()?;
    if lamps.is_empty() {
        return Err(NO_LAMP.into());
    }
    for lamp in &lamps {
        println!("{lamp}");
    }
    Ok(())
}

const NO_LAMP: &str = "\
Aucune lampe trouvée. À vérifier :
  - la lampe est allumée et sur le même Wi-Fi que cet ordinateur ;
  - son firmware contient ta clé (elle le dit au démarrage : « Updates: running version … ») ;
  - macOS autorise ton terminal : Réglages Système > Confidentialité et sécurité > Réseau local.";

fn send(address: Option<IpAddr>) -> Result<()> {
    let network = Lamps::new()?;
    let (lamp, version) = transfer(&network, address, &[])?;

    println!("La lampe redémarre…");
    let restarted = network.wait_for_restart(&lamp, version, RESTART_TIMEOUT)?;
    println!(
        "{restarted}\nElle met la nouvelle version à l'essai ({} s)…",
        TRIAL.as_secs()
    );
    // A lamp that crashed meanwhile is back with its old version, or on its
    // way: the same wait tells.
    std::thread::sleep(TRIAL);
    network.wait_for_restart(&lamp, version, RESTART_TIMEOUT)?;
    println!("Mise à jour réussie.");
    Ok(())
}

/// Sends a program that crashes, and checks that the lamp comes back with the
/// version it had.
fn crash_test() -> Result<()> {
    let network = Lamps::new()?;
    // An older lamp would keep restarting on the bad program.
    let current = only_one(network.find()?)?;
    if !has_trials(current.version()) {
        return Err(format!(
            "{current}\nSon firmware ne sait pas encore revenir en arrière : mets-la d'abord à jour."
        )
        .into());
    }
    let (lamp, version) = transfer(
        &network,
        Some(current.address.ip()),
        &["--features", "crash-test"],
    )?;

    println!("La lampe redémarre sur la version {version}, qui va planter…");
    network
        .wait_for_restart(&lamp, version, RESTART_TIMEOUT)
        .map_err(|err| {
            format!("{err}\nLa version qui plante n'a pas été vue : essai non concluant.")
        })?;
    println!(
        "Elle l'a démarrée. Attente du retour à la version {}…",
        lamp.version()
    );
    let back = network.wait_for_restart(&lamp, lamp.version(), RESTART_TIMEOUT)?;
    println!("{back}\nEssai réussi : la lampe est revenue seule à sa version.");
    Ok(())
}

/// Whether this version of the firmware puts what it receives on trial.
fn has_trials(version: Version) -> bool {
    Version::parse("0.3.0").is_some_and(|first| version >= first)
}

/// Builds, signs and sends the firmware. Returns the lamp as it was before,
/// and the version sent.
fn transfer(
    network: &Lamps,
    address: Option<IpAddr>,
    build_options: &[&str],
) -> Result<(FoundLamp, Version)> {
    let key = keys::load(&keys::secret_path()?, &keys::public_path())?;

    // The lamp first: no need to build if there is none.
    let lamp = match address {
        Some(address) => network
            .ask(SocketAddr::new(address, PORT))?
            .ok_or(NO_LAMP)?,
        None => only_one(network.find()?)?,
    };
    println!("{lamp}");

    let program = Program::build(build_options)?;
    let version = program.version()?;
    if version <= lamp.version() {
        return Err(format!(
            "Le firmware est en version {version}, la lampe en {} : augmente `version` dans \
             crates/firmware/Cargo.toml.",
            lamp.version()
        )
        .into());
    }

    println!(
        "Envoi de la version {version} ({} Ko)",
        program.image.len() / 1024
    );
    let offer = Offer::new(version.number(), &program.image).ok_or("programme vide")?;
    let mut sender = Sender::new(offer.sign(&key), &program.image).ok_or("programme trop gros")?;
    let started = Instant::now();
    network.send(lamp.address, &mut sender, |sent| {
        print!("\r{:3} %", sent * 100 / program.image.len());
        // Without a line end, the terminal would wait before showing it.
        let _ = stdout().flush();
    })?;
    println!("\rReçu et vérifié en {} s.", started.elapsed().as_secs());

    Ok((lamp, version))
}

/// The lamp to update when no address is given.
fn only_one(lamps: Vec<FoundLamp>) -> Result<FoundLamp> {
    match lamps[..] {
        [] => Err(NO_LAMP.into()),
        [lamp] => Ok(lamp),
        _ => {
            let list: Vec<String> = lamps.iter().map(FoundLamp::to_string).collect();
            Err(format!(
                "Plusieurs lampes : précise l'adresse de celle à mettre à jour.\n{}",
                list.join("\n")
            )
            .into())
        }
    }
}

/// The lamp's refusals, for the user.
fn explain(reason: Refusal) -> &'static str {
    match reason {
        Refusal::BadSignature => "elle ne reconnaît pas ta clé : flashe-la une fois par USB",
        Refusal::NotNewer => "elle a déjà cette version, ou une plus récente",
        Refusal::BadSize => "le programme est trop gros",
        Refusal::BadDigest => "le programme reçu est abîmé : recommence",
        Refusal::Storage => "elle n'arrive pas à écrire dans sa flash",
        Refusal::UnknownSession => "elle a oublié la mise à jour en cours : recommence",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn older_lamps_cannot_go_back() {
        let has = |text| has_trials(Version::parse(text).unwrap());
        assert!(!has("0.2.0"));
        assert!(!has("0.2.1"));
        assert!(has("0.3.0"));
        assert!(has("1.0.0"));
    }
}
