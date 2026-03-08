use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;

use crate::config::Config;
use crate::flake::{ConfigEntry, ConfigKind};

#[derive(Debug)]
pub enum RunMsg {
    Started(usize),
    Done(usize, bool),
}

pub fn build_command(entry: &ConfigEntry, config: &Config) -> String {
    let template = match entry.kind {
        ConfigKind::NixOS => &config.commands.nixos,
        ConfigKind::HomeManager => &config.commands.home_manager,
        ConfigKind::Colmena => &config.commands.colmena,
    };
    template
        .replace("{path}", &config.flake.path)
        .replace("{name}", &entry.name)
}

/// Spawn a background thread that runs all commands and sends progress via `tx`.
/// The channel disconnects when all work is done.
pub fn start(entries: Vec<ConfigEntry>, config: Config, parallel: bool, tx: mpsc::SyncSender<RunMsg>) {
    thread::spawn(move || {
        if parallel {
            let handles: Vec<_> = entries
                .iter()
                .enumerate()
                .map(|(i, entry)| {
                    let cmd = build_command(entry, &config);
                    let tx = tx.clone();
                    thread::spawn(move || {
                        tx.send(RunMsg::Started(i)).ok();
                        let ok = run_shell(&cmd);
                        tx.send(RunMsg::Done(i, ok)).ok();
                    })
                })
                .collect();
            // Drop original tx so the channel disconnects once all workers finish
            drop(tx);
            for h in handles {
                h.join().ok();
            }
        } else {
            for (i, entry) in entries.iter().enumerate() {
                let cmd = build_command(entry, &config);
                tx.send(RunMsg::Started(i)).ok();
                let ok = run_shell(&cmd);
                tx.send(RunMsg::Done(i, ok)).ok();
            }
        }
    });
}

fn run_shell(cmd: &str) -> bool {
    Command::new("sh")
        .args(["-c", cmd])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}
