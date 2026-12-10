//! Events sent from worker threads to the UI.
//!
//! Every long operation (export, download, install, GitHub sync) runs on a
//! `std::thread` and reports through this channel. The UI drains the channel on
//! every frame, so logs and progress bars stay live without any async runtime
//! inside the rendering loop.

use crate::core::scan::ScanReport;
use crate::model::{ActionRunState, Manifest, Profile};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use tempfile::TempDir;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogLevel {
    Info,
    Success,
    Warn,
    Error,
    Command,
}

#[derive(Debug)]
pub enum BusEvent {
    Log {
        source: String,
        level: LogLevel,
        message: String,
    },
    Progress {
        source: String,
        label: String,
        done: u64,
        total: u64,
        /// Bytes read from the source files so far.
        bytes_done: u64,
        /// Total number of bytes to process (0 when unknown).
        bytes_total: u64,
        /// Bytes already written to the output (compressed size so far).
        output_bytes: u64,
        /// File currently being processed, for the live status line.
        file: Option<String>,
    },
    ActionState {
        index: usize,
        state: ActionRunState,
        message: String,
    },
    Exported {
        path: PathBuf,
        size: u64,
    },
    Inspected {
        manifest: Box<Manifest>,
        temp_dir: TempDir,
        archive_path: PathBuf,
    },
    PulledProfile {
        profile: Box<Profile>,
    },
    Scanned {
        report: Box<ScanReport>,
    },
    Done {
        source: String,
        ok: bool,
        message: String,
    },
}

/// Cheap cloneable handle used by background jobs.
#[derive(Clone)]
pub struct Bus {
    tx: Sender<BusEvent>,
}

impl Bus {
    pub fn channel() -> (Self, Receiver<BusEvent>) {
        let (tx, rx) = mpsc::channel();
        (Self { tx }, rx)
    }

    pub fn send(&self, event: BusEvent) {
        // The receiver only goes away when the app exits; ignoring the error is
        // fine in that case.
        let _ = self.tx.send(event);
    }

    pub fn log(&self, source: impl Into<String>, level: LogLevel, message: impl Into<String>) {
        self.send(BusEvent::Log {
            source: source.into(),
            level,
            message: message.into(),
        });
    }

    pub fn info(&self, source: impl Into<String>, message: impl Into<String>) {
        self.log(source, LogLevel::Info, message);
    }

    pub fn success(&self, source: impl Into<String>, message: impl Into<String>) {
        self.log(source, LogLevel::Success, message);
    }

    pub fn warn(&self, source: impl Into<String>, message: impl Into<String>) {
        self.log(source, LogLevel::Warn, message);
    }

    pub fn error(&self, source: impl Into<String>, message: impl Into<String>) {
        self.log(source, LogLevel::Error, message);
    }

    pub fn command(&self, source: impl Into<String>, message: impl Into<String>) {
        self.log(source, LogLevel::Command, message);
    }

    pub fn progress(
        &self,
        source: impl Into<String>,
        label: impl Into<String>,
        done: u64,
        total: u64,
    ) {
        self.send(BusEvent::Progress {
            source: source.into(),
            label: label.into(),
            done,
            total,
            bytes_done: 0,
            bytes_total: 0,
            output_bytes: 0,
            file: None,
        });
    }

    /// Progress event with real byte counters, used by the archive engine.
    #[allow(clippy::too_many_arguments)]
    pub fn progress_bytes(
        &self,
        source: impl Into<String>,
        label: impl Into<String>,
        done: u64,
        total: u64,
        bytes_done: u64,
        bytes_total: u64,
        output_bytes: u64,
        file: Option<String>,
    ) {
        self.send(BusEvent::Progress {
            source: source.into(),
            label: label.into(),
            done,
            total,
            bytes_done,
            bytes_total,
            output_bytes,
            file,
        });
    }

    pub fn action(&self, index: usize, state: ActionRunState, message: impl Into<String>) {
        self.send(BusEvent::ActionState {
            index,
            state,
            message: message.into(),
        });
    }

    pub fn done(&self, source: impl Into<String>, ok: bool, message: impl Into<String>) {
        self.send(BusEvent::Done {
            source: source.into(),
            ok,
            message: message.into(),
        });
    }
}
