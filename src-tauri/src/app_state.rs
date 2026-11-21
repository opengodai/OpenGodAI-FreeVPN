//! Shared application state. Engine access remains serialized across IPC adapters.
use crate::engine::Engine;
use std::sync::{Arc, Mutex};
pub(crate) struct AppState(pub(crate) Arc<Mutex<Engine>>);
