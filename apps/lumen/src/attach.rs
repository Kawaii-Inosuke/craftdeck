//! AI apps in the window the person already has open: once one is connected (the Agent panel), the
//! window answers on the port and token its server uses (`~/.design-canvas/control.json`,
//! `lumen_ui_egui::ai_apps`), instead of the server opening a second window.
//!
//! One window has the port at a time. The others keep asking, so when it closes the next takes over.

use std::net::TcpListener;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

use crate::control_server::{self, Running};

/// How often a window without the port asks for it.
const EVERY: Duration = Duration::from_secs(3);

#[derive(Default)]
struct State {
    stopped: bool,
    running: Option<Running>,
}

/// The window's place in the queue for the port.
pub struct Attached(Arc<(Mutex<State>, Condvar)>);

/// Serve with `serve` as soon as an AI app is connected (`settings`) and the port is free.
pub fn start(
    settings: impl Fn() -> Option<(u16, String)> + Send + 'static,
    serve: impl Fn(TcpListener, String) -> std::io::Result<Running> + Send + 'static,
) -> Attached {
    let shared: Arc<(Mutex<State>, Condvar)> = Arc::default();
    let state = shared.clone();
    let spawned = std::thread::Builder::new().name("lumen-attach".into()).spawn(move || {
        loop {
            let listener = settings().and_then(|(port, token)| Some((control_server::bind(port, Duration::ZERO).ok()?, token)));
            let mut s = state.0.lock().unwrap_or_else(PoisonError::into_inner);
            if s.stopped {
                return;
            }
            if let Some((listener, token)) = listener {
                match serve(listener, token) {
                    Ok(running) => {
                        s.running = Some(running);
                        return;
                    }
                    Err(e) => log::error!("AI apps can't reach this window: {e}"),
                }
            }
            let (s, _) = state.1.wait_timeout(s, EVERY).unwrap_or_else(PoisonError::into_inner);
            if s.stopped {
                return;
            }
        }
    });
    if let Err(e) = spawned {
        log::error!("AI apps can't reach this window: {e}");
    }
    Attached(shared)
}

impl Attached {
    /// Let the port go: another window, or the next start, takes it.
    pub fn stop(&self) {
        let running = {
            let mut s = self.0.0.lock().unwrap_or_else(PoisonError::into_inner);
            s.stopped = true;
            s.running.take()
        };
        self.0.1.notify_all();
        if let Some(r) = running {
            r.stop();
        }
    }
}
