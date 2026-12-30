//! The firmware, ready to be sent.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use ota::Version;

use crate::Result;

/// The compiled firmware, relative to its folder.
const ELF: &str = "target/riscv32imac-unknown-none-elf/release/firmware";
/// The same, converted to what goes in the flash.
const IMAGE: &str = "target/firmware-update.bin";

// Where things are in the image: a header (24 bytes) and the first segment's
// (8), then the "app descriptor" that `esp_app_desc!` puts first in the
// program. See ESP-IDF, "App Image Format".
const IMAGE_MAGIC: u8 = 0xE9;
const CHIP_ID: usize = 12;
const ESP32_C6: [u8; 2] = 13u16.to_le_bytes();
const DESCRIPTOR: usize = 24 + 8;
const DESCRIPTOR_MAGIC: [u8; 4] = 0xABCD_5432u32.to_le_bytes();
const VERSION: usize = DESCRIPTOR + 16;
const VERSION_LEN: usize = 32;

pub fn firmware_dir() -> PathBuf {
    // Next to this crate's folder, known when it was compiled.
    Path::new(env!("CARGO_MANIFEST_DIR")).with_file_name("firmware")
}

pub struct Program {
    /// The exact bytes the lamp writes in its flash.
    pub image: Vec<u8>,
}

impl Program {
    /// Compiles the firmware, with these extra Cargo options, and converts it.
    pub fn build(options: &[&str]) -> Result<Self> {
        run(Command::new("cargo")
            .args(["build", "--release"])
            .args(options))?;
        run(Command::new("espflash").args([
            "save-image",
            "--chip",
            "esp32c6",
            "--flash-size",
            "8mb",
            ELF,
            IMAGE,
        ]))?;
        Ok(Self {
            image: fs::read(firmware_dir().join(IMAGE))?,
        })
    }

    /// The version written in the program itself: the one the lamp will
    /// announce once it runs it.
    pub fn version(&self) -> Result<Version> {
        read_version(&self.image)
            .ok_or_else(|| "le fichier compilé n'est pas un firmware pour l'ESP32-C6".into())
    }
}

/// Runs a command in the firmware's folder, showing what it prints.
fn run(command: &mut Command) -> Result<()> {
    let name = command.get_program().to_string_lossy().into_owned();
    let status = command
        .current_dir(firmware_dir())
        // Set by the `cargo run` that started us: the firmware has its own
        // toolchain (`rust-toolchain.toml`).
        .env_remove("RUSTUP_TOOLCHAIN")
        .status()
        .map_err(|err| format!("{name} : {err}"))?;
    if !status.success() {
        return Err(format!("{name} a échoué").into());
    }
    Ok(())
}

fn read_version(image: &[u8]) -> Option<Version> {
    let is_firmware = image.first() == Some(&IMAGE_MAGIC)
        && image.get(CHIP_ID..CHIP_ID + 2)? == ESP32_C6
        && image.get(DESCRIPTOR..DESCRIPTOR + 4)? == DESCRIPTOR_MAGIC;
    if !is_firmware {
        return None;
    }
    // Text, then zeros up to 32 bytes.
    let field = image.get(VERSION..VERSION + VERSION_LEN)?;
    let text = field.split(|&byte| byte == 0).next()?;
    Version::parse(str::from_utf8(text).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image() -> Vec<u8> {
        let mut image = vec![0; 200];
        image[0] = IMAGE_MAGIC;
        image[CHIP_ID..CHIP_ID + 2].copy_from_slice(&ESP32_C6);
        image[DESCRIPTOR..DESCRIPTOR + 4].copy_from_slice(&DESCRIPTOR_MAGIC);
        image[VERSION..VERSION + 5].copy_from_slice(b"1.2.3");
        image
    }

    #[test]
    fn the_version_is_read_from_the_image() {
        assert_eq!(read_version(&image()), Version::parse("1.2.3"));
    }

    #[test]
    fn other_files_are_refused() {
        assert_eq!(read_version(&[]), None);
        assert_eq!(read_version(&image()[..60]), None, "cut short");
        for position in [0, CHIP_ID, DESCRIPTOR, VERSION] {
            let mut other = image();
            other[position] = 0xFF;
            assert_eq!(read_version(&other), None, "byte {position}");
        }
    }
}
