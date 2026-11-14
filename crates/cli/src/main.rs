//! `keyknob`: probe, back up, restore and remap the AULA F75 Pro from the command line.

use clap::{Parser, Subcommand};
use keyknob_core::action::Action;
use keyknob_core::backup::Backup;
use keyknob_core::keyboard::{Keyboard, LAYERS};
use keyknob_core::report::format_probe;
use keyknob_core::transport::{HidTransport, RealSleep};
use keyknob_core::Error;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

type Kb = Keyboard<HidTransport, RealSleep>;

#[derive(Parser)]
#[command(name = "keyknob", version, about = "Configure the AULA F75 Pro (USB-C cable required for changes)")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Read everything (read-only) and print a report; saves a first backup automatically
    Probe {
        /// Also write the report to this file
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Save the keyboard's key layers and lighting block to a file
    Backup { file: PathBuf },
    /// Write the key layers from a backup file back to the keyboard
    Restore { file: PathBuf },
    /// Show what one key slot does
    Get { layer: u8, slot: usize },
    /// Change one key slot, e.g. `keyknob set 0 120 key:f14`
    ///
    /// SPEC: disabled | fn | key:[ctrl+shift+…+]<name|0xNN> | consumer:0xNNNN |
    /// mouse:<1|2|4|8|16> | firmware:0xNN | raw:<8 hex digits>
    Set {
        layer: u8,
        slot: usize,
        spec: String,
        /// Allow removing the last Fn key of a layer
        #[arg(long)]
        force: bool,
    },
}

fn open() -> Result<Kb, Error> {
    Ok(Keyboard::new(HidTransport::open()?, RealSleep))
}

fn backup_dir() -> PathBuf {
    dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("keyknob")
}

/// Takes a backup into the data dir the first time Keyknob talks to this board.
fn ensure_auto_backup(kb: &mut Kb) -> Result<(), Error> {
    let dir = backup_dir();
    let has_one = std::fs::read_dir(&dir)
        .map(|rd| rd.flatten().any(|e| e.file_name().to_string_lossy().ends_with(".keyknob.json")))
        .unwrap_or(false);
    if has_one {
        return Ok(());
    }
    std::fs::create_dir_all(&dir).map_err(|e| Error::Io(format!("{}: {e}", dir.display())))?;
    let stamp = humantime::format_rfc3339_seconds(std::time::SystemTime::now()).to_string().replace(':', "-");
    let path = dir.join(format!("backup-{stamp}.keyknob.json"));
    Backup::take(kb)?.save(&path)?;
    eprintln!("Saved a first backup of your keyboard to {}", path.display());
    Ok(())
}

fn check_layer(layer: u8) -> Result<(), Error> {
    if layer >= LAYERS {
        return Err(Error::BadLayer(format!("layer {layer} does not exist (0..{})", LAYERS - 1)));
    }
    Ok(())
}

fn run(cmd: Cmd) -> Result<(), Error> {
    match cmd {
        Cmd::Probe { out } => {
            let mut kb = open()?;
            if let Err(e) = ensure_auto_backup(&mut kb) {
                eprintln!("Warning: couldn't save a first backup ({e}). Nothing will be written until that works.");
            }
            let mut layers = vec![];
            let mut raw = String::new();
            for i in 0..LAYERS {
                match kb.read_layer_raw(i) {
                    Ok(l) => {
                        if let Err(e) = l.check_sane() {
                            raw.push_str(&format!("Layer {i} sanity check failed: {e}\n"));
                        }
                        layers.push(Some(l));
                    }
                    Err(e) => {
                        let bytes = kb.read_reply_raw(0x03, i, 512).map(|b| hex_dump(&b)).unwrap_or_else(|e| e.to_string());
                        raw.push_str(&format!("Layer {i} unreadable ({e}); raw reply: {bytes}\n"));
                        layers.push(None);
                    }
                }
            }
            let led = match kb.read_led() {
                Ok(l) => Some(l),
                Err(e) => {
                    let bytes = kb.read_reply_raw(0x04, 0, 128).map(|b| hex_dump(&b)).unwrap_or_else(|e| e.to_string());
                    raw.push_str(&format!("LED block unreadable ({e}); raw reply: {bytes}\n"));
                    None
                }
            };
            let mut report = format_probe(&layers, led.as_ref());
            if !raw.is_empty() {
                report.push_str("\nProblems:\n");
                report.push_str(&raw);
            }
            print!("{report}");
            if let Some(p) = out {
                write_file(&p, &report)?;
            }
        }
        Cmd::Backup { file } => {
            let mut kb = open()?;
            Backup::take(&mut kb)?.save(&file)?;
            println!("Saved {}", file.display());
        }
        Cmd::Restore { file } => {
            let b = Backup::load(&file)?;
            let mut kb = open()?;
            ensure_auto_backup(&mut kb)?;
            b.restore(&mut kb)?;
            println!("Restored key layers from {}", file.display());
        }
        Cmd::Get { layer, slot } => {
            check_layer(layer)?;
            let mut kb = open()?;
            let l = kb.read_layer(layer)?;
            if slot >= keyknob_core::layer::SLOTS {
                return Err(Error::ReservedSlot);
            }
            let a = l.get(slot);
            println!("L{layer} slot {slot}: {} {}", hex_bytes(&a), a.describe());
        }
        Cmd::Set { layer, slot, spec, force } => {
            check_layer(layer)?;
            let action = Action::parse(&spec)?;
            let mut kb = open()?;
            ensure_auto_backup(&mut kb)?;
            let mut l = kb.read_layer(layer)?;
            let before = l.get(slot.min(keyknob_core::layer::SLOTS - 1));
            l.set(slot, action, force)?;
            kb.write_layer_verified(&l)?;
            println!("L{layer} slot {slot}: {} → {}", before.describe(), action.describe());
        }
    }
    Ok(())
}

fn hex_dump(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn hex_bytes(a: &Action) -> String {
    a.to_bytes().iter().map(|b| format!("{b:02x}")).collect()
}

fn write_file(p: &Path, s: &str) -> Result<(), Error> {
    std::fs::write(p, s).map_err(|e| Error::Io(format!("{}: {e}", p.display())))
}

fn main() -> ExitCode {
    match run(Cli::parse().cmd) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            match e {
                Error::NotConnected | Error::PermissionDenied(_) => ExitCode::from(2),
                _ => ExitCode::from(1),
            }
        }
    }
}
