//! Keep each CLI invocation's inputs and outputs together through the assertions.

use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

pub struct Folder {
    root: PathBuf,
    path: PathBuf,
}

pub fn folder(name: &str) -> Folder {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let pid = std::process::id();
    let root = loop {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("fptool-test-{pid}-{id}"));
        match std::fs::create_dir(&path) {
            Ok(()) => break path,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => panic!("cannot create a CLI test directory: {e}"),
        }
    };
    // The path alias test refers to its own directory by name through "..".
    let path = root.join(name);
    let dir = Folder { root, path };
    std::fs::create_dir(&dir.path).expect("a test folder");
    dir
}

impl Deref for Folder {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.path
    }
}

impl AsRef<Path> for Folder {
    fn as_ref(&self) -> &Path {
        &self.path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        if let Err(e) = std::fs::remove_dir_all(&self.root) {
            eprintln!("cannot remove {}: {e}", self.root.display());
        }
    }
}

pub fn command(dir: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_fptool"));
    command.current_dir(dir).args(args);
    command
}

pub fn fptool(dir: &Path, args: &[&str]) -> Output {
    command(dir, args).output().expect("runs")
}
