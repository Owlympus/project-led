//! The owner's key: a pair of files. The secret one signs the updates and
//! never leaves this computer; the public one goes into the firmware.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use ota::{PublicKeyText, SigningKey, parse_public_key};

use crate::Result;

/// The size of a secret key, in bytes.
const SECRET_LEN: usize = 32;

/// `~/.config/project-led/update-key`: outside the repository, which is
/// public.
pub fn secret_path() -> Result<PathBuf> {
    let home = std::env::var_os("HOME").ok_or("dossier personnel inconnu (HOME)")?;
    Ok(Path::new(&home).join(".config/project-led/update-key"))
}

/// In the firmware's folder, which includes it when it is compiled.
pub fn public_path() -> PathBuf {
    crate::program::firmware_dir().join("update-key.pub")
}

/// Creates the key pair. Never replaces a secret key: lamps in service would
/// refuse the updates signed with the new one.
pub fn create(secret: &Path, public: &Path) -> Result<()> {
    if let Some(folder) = secret.parent() {
        // 0o700, 0o600: only for this user, like SSH keys.
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(folder)?;
    }
    let key = random_key()?;
    // `create_new` fails if the file is already there, in a single step.
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(secret)
        .map_err(|err| format!("{} : {err}. Rien n'a été changé.", secret.display()))?;
    file.write_all(&key.to_bytes())?;
    fs::write(public, format!("{}\n", PublicKeyText(key.verifying_key())))?;
    Ok(())
}

fn random_key() -> Result<SigningKey> {
    loop {
        let mut bytes = [0; SECRET_LEN];
        getrandom::fill(&mut bytes)?;
        // Nearly every series of 32 bytes is a valid key: this never loops
        // in practice.
        if let Ok(key) = SigningKey::from_slice(&bytes) {
            return Ok(key);
        }
    }
}

/// Reads the secret key, and checks that the firmware has the public one
/// that goes with it: a lamp updated with another key would refuse every
/// update after that one.
pub fn load(secret: &Path, public: &Path) -> Result<SigningKey> {
    let bytes = fs::read(secret).map_err(|err| {
        format!(
            "Clé secrète illisible ({} : {err}). Pour la créer : cargo run -p updater -- key",
            secret.display()
        )
    })?;
    let key = SigningKey::from_slice(&bytes)
        .map_err(|_| format!("{} n'est pas une clé secrète", secret.display()))?;
    if parse_public_key(&fs::read_to_string(public)?) != Some(*key.verifying_key()) {
        return Err(format!(
            "{} ne correspond pas à ta clé secrète : la lampe refuserait les mises à jour suivantes.",
            public.display()
        )
        .into());
    }
    Ok(key)
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    /// An empty folder, removed at the end of the test (`Drop`).
    struct TestFolder(PathBuf);

    impl TestFolder {
        fn new(name: &str) -> Self {
            let folder =
                std::env::temp_dir().join(format!("updater-{name}-{}", std::process::id()));
            fs::create_dir(&folder).unwrap();
            Self(folder)
        }

        fn paths(&self) -> (PathBuf, PathBuf) {
            (self.0.join("config/key"), self.0.join("key.pub"))
        }
    }

    impl Drop for TestFolder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_new_key_is_private_and_can_be_read_back() {
        let folder = TestFolder::new("new");
        let (secret, public) = folder.paths();
        create(&secret, &public).unwrap();
        load(&secret, &public).unwrap();
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&secret), 0o600);
        assert_eq!(mode(secret.parent().unwrap()), 0o700);
    }

    #[test]
    fn a_key_is_never_replaced() {
        let folder = TestFolder::new("again");
        let (secret, public) = folder.paths();
        create(&secret, &public).unwrap();
        let before = (fs::read(&secret).unwrap(), fs::read(&public).unwrap());
        assert!(create(&secret, &public).is_err());
        let after = (fs::read(&secret).unwrap(), fs::read(&public).unwrap());
        assert_eq!(before, after);
    }

    #[test]
    fn a_firmware_with_another_key_is_refused() {
        let folder = TestFolder::new("other");
        let (secret, public) = folder.paths();
        create(&secret, &public).unwrap();
        let other = SigningKey::from_slice(&[7; SECRET_LEN]).unwrap();
        for wrong in [
            String::new(),
            PublicKeyText(other.verifying_key()).to_string(),
        ] {
            fs::write(&public, wrong).unwrap();
            assert!(load(&secret, &public).is_err());
        }
    }
}
