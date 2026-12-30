//! How the launcher starts the app. The bundler writes this file into the payload.

use serde::{Deserialize, Serialize};

pub const LAUNCH_FILE: &str = "launch.json";

#[derive(Debug, Serialize, Deserialize)]
pub struct Launch {
    /// The file that Node.js runs, relative to the directory of the app.
    pub main: String,
    pub directory: StartDirectory,
}

/// The working directory of the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StartDirectory {
    /// The directory with the unpacked app.
    App,
    /// The directory of the person who starts the executable.
    Caller,
}
