use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use ardia_platform::OsKind;

const RATE: u32 = 44100;
const VOICES: [(f32, f32); 2] = [(880.0, 0.075), (1318.5, 0.115)];
static TINGS: AtomicU64 = AtomicU64::new(0);

fn samples() -> Vec<i16> {
    let mut out = Vec::new();
    for (freq, seconds) in VOICES {
        let count = (RATE as f32 * seconds) as usize;
        for n in 0..count {
            let at = n as f32 / RATE as f32;
            let envelope = (1.0 - at / seconds).clamp(0.0, 1.0).powf(2.4);
            let wave = (at * freq * std::f32::consts::TAU).sin();
            out.push((wave * envelope * 0.32 * i16::MAX as f32) as i16);
        }
    }
    out
}

fn wav() -> Vec<u8> {
    let pcm = samples();
    let data = pcm.len() * 2;
    let mut out = Vec::with_capacity(44 + data);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data as u32).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data as u32).to_le_bytes());
    for value in pcm {
        out.extend_from_slice(&value.to_le_bytes());
    }
    out
}

fn players(path: &Path) -> Vec<(String, Vec<String>)> {
    let file = path.display().to_string();
    match OsKind::current() {
        OsKind::Mac => vec![("afplay".to_owned(), vec![file])],
        OsKind::Windows => vec![(
            "powershell".to_owned(),
            vec![
                "-NoProfile".to_owned(),
                "-Command".to_owned(),
                format!("(New-Object System.Media.SoundPlayer '{file}').PlaySync()"),
            ],
        )],
        OsKind::Linux => vec![
            ("paplay".to_owned(), vec![file.clone()]),
            ("pw-play".to_owned(), vec![file.clone()]),
            ("aplay".to_owned(), vec!["-q".to_owned(), file.clone()]),
            ("canberra-gtk-play".to_owned(), vec!["-f".to_owned(), file]),
        ],
    }
}

pub fn ring() {
    let count = TINGS.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "orbit-ting-{}-{count}.wav",
        std::process::id()
    ));
    if std::fs::write(&path, wav()).is_err() {
        return;
    }
    for (program, args) in players(&path) {
        let mut child = Command::new(&program);
        child.args(&args);
        child.stdout(Stdio::null());
        child.stderr(Stdio::null());
        if let Ok(mut child) = child.spawn() {
            std::thread::spawn(move || {
                let _ = child.wait();
                let _ = std::fs::remove_file(&path);
            });
            return;
        }
    }
    let _ = std::fs::remove_file(&path);
}
