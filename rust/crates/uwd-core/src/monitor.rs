use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::{OpenProcess, WaitForSingleObject};

use crate::diagnostics;
use crate::patcher;
use crate::status::{StatusKind, StatusReport};

const SYNCHRONIZE: u32 = 0x0010_0000;
const WAIT_TIMEOUT: u32 = 258;

pub enum MonitorCommand {
    Enable,
    Disable,
    Shutdown,
}

#[derive(Clone, Debug)]
pub struct MonitorEvent {
    pub report: StatusReport,
    pub enabled: bool,
}

pub struct MonitorHandle {
    commands: Sender<MonitorCommand>,
    events: Receiver<MonitorEvent>,
}

impl MonitorHandle {
    pub fn spawn() -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel::<MonitorCommand>();
        let (event_tx, event_rx) = mpsc::channel::<MonitorEvent>();
        thread::Builder::new()
            .name("uwd-monitor".to_string())
            .spawn(move || {
                let mut worker = Worker {
                    rx: cmd_rx,
                    tx: event_tx,
                    enabled: true,
                };
                worker.run();
            })
            .expect("spawn monitor thread");
        Self {
            commands: cmd_tx,
            events: event_rx,
        }
    }

    pub fn send(&self, command: MonitorCommand) {
        let _ = self.commands.send(command);
    }

    pub fn try_recv(&self) -> Option<MonitorEvent> {
        self.events.try_recv().ok()
    }
}

enum Flow {
    Continue,
    Disabled,
    Quit,
}

struct Worker {
    rx: Receiver<MonitorCommand>,
    tx: Sender<MonitorEvent>,
    enabled: bool,
}

impl Worker {
    fn emit(&self, report: StatusReport) {
        let line = format!(
            "Status {:?}{}{}",
            report.kind,
            if report.process_id != 0 {
                format!(" (Explorer PID {})", report.process_id)
            } else {
                String::new()
            },
            if report.detail.is_empty() {
                String::new()
            } else {
                format!(": {}", report.detail)
            }
        );
        diagnostics::write(&line);
        let _ = self.tx.send(MonitorEvent {
            report,
            enabled: self.enabled,
        });
    }

    fn acceptable_restore(report: &StatusReport) -> bool {
        matches!(
            report.kind,
            StatusKind::Restored
                | StatusKind::AlreadyRestored
                | StatusKind::ExplorerNotRunning
                | StatusKind::ExplorerExited
        )
    }

    fn drain_commands(&mut self) -> Flow {
        loop {
            match self.rx.try_recv() {
                Ok(MonitorCommand::Shutdown) => return Flow::Quit,
                Ok(MonitorCommand::Enable) => {
                    if !self.enabled {
                        self.enabled = true;
                        self.emit(StatusReport::looking_for_routine());
                        return Flow::Continue;
                    }
                }
                Ok(MonitorCommand::Disable) => {
                    if self.enabled {
                        if self.restore_now() {
                            return Flow::Disabled;
                        }
                    }
                }
                Err(mpsc::TryRecvError::Empty) => return Flow::Continue,
                Err(mpsc::TryRecvError::Disconnected) => return Flow::Quit,
            }
        }
    }

    /// Stops monitoring and restores the original watermark bytes.
    /// Returns true when the switch is now off; on failure it stays on.
    fn restore_now(&mut self) -> bool {
        self.enabled = false;
        self.emit(StatusReport::restoring());
        let result = patcher::restore_now();
        let success = Self::acceptable_restore(&result);
        // Keep the switch state in sync with the real result: a failed restore
        // turns monitoring back on so the UI reverts the toggle.
        self.enabled = !success;
        self.emit(result);
        success
    }

    fn sleep_checked(&mut self, duration: Duration) -> Flow {
        let deadline = Instant::now() + duration;
        loop {
            let flow = self.drain_commands();
            if !matches!(flow, Flow::Continue) {
                return flow;
            }
            let now = Instant::now();
            if now >= deadline {
                return Flow::Continue;
            }
            let remaining = deadline - now;
            match self
                .rx
                .recv_timeout(remaining.min(Duration::from_millis(200)))
            {
                Ok(MonitorCommand::Shutdown) => return Flow::Quit,
                Ok(MonitorCommand::Enable) => {
                    if !self.enabled {
                        self.enabled = true;
                        self.emit(StatusReport::looking_for_routine());
                    }
                }
                Ok(MonitorCommand::Disable) => {
                    if self.enabled && self.restore_now() {
                        return Flow::Disabled;
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Flow::Quit,
            }
        }
    }

    fn wait_for_explorer_exit(&mut self, pid: u32) -> Flow {
        let handle = unsafe { OpenProcess(SYNCHRONIZE, 0, pid) };
        if handle.is_null() {
            return Flow::Continue;
        }
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            let flow = self.drain_commands();
            if !matches!(flow, Flow::Continue) {
                unsafe {
                    CloseHandle(handle);
                }
                return flow;
            }
            if Instant::now() >= deadline {
                break;
            }
            let wait = unsafe { WaitForSingleObject(handle, 200) };
            if wait == WAIT_OBJECT_0 {
                break;
            }
            if wait != WAIT_TIMEOUT && wait == u32::MAX {
                break;
            }
        }
        unsafe {
            CloseHandle(handle);
        }
        Flow::Continue
    }

    fn monitor_loop(&mut self) -> Flow {
        self.emit(StatusReport::watching());
        let mut last_pid: u32 = 0;
        let mut needs_retry = false;
        let mut retry_attempt: u32 = 0;
        let mut waiting_logged = false;
        let mut waiting_since = Instant::now();

        loop {
            let flow = self.drain_commands();
            if !matches!(flow, Flow::Continue) {
                return flow;
            }
            match patcher::find_explorer_pid() {
                None => {
                    if !waiting_logged {
                        waiting_logged = true;
                        waiting_since = Instant::now();
                        diagnostics::write("Shell desktop (Explorer) is not available yet; waiting.");
                    }
                    // Poll very quickly right after sign-in while Explorer is
                    // still starting so the watermark is patched as soon as the
                    // shell window appears, then relax to a 1 s idle check.
                    let delay = if waiting_since.elapsed() < Duration::from_secs(20) {
                        Duration::from_millis(50)
                    } else {
                        Duration::from_secs(1)
                    };
                    let flow = self.sleep_checked(delay);
                    if !matches!(flow, Flow::Continue) {
                        return flow;
                    }
                    let _ = self.drain_commands();
                    continue;
                }
                Some(pid) => {
                    waiting_logged = false;
                    if pid != last_pid || needs_retry {
                        last_pid = pid;
                        self.emit(StatusReport::explorer_restarted(pid));
                        let result = patcher::apply(pid);
                        self.emit(result.clone());
                        if result.is_applied() {
                            diagnostics::timing("watermark ready");
                            needs_retry = false;
                            retry_attempt = 0;
                        } else {
                            needs_retry = true;
                            let delay_ms: u64 = match result.kind {
                                // Transient Explorer/startup races: retry every 100 ms
                                // while the shell is coming up, then relax to 500 ms.
                                StatusKind::ExplorerExited
                                | StatusKind::ExplorerNotRunning
                                | StatusKind::Shell32Missing => {
                                    if retry_attempt < 20 { 100 } else { 500 }
                                }
                                // Network/symbol failures at sign-in: short exponential backoff.
                                _ => (2_000u64 << retry_attempt.min(4)).min(30_000),
                            };
                            retry_attempt = retry_attempt.saturating_add(1);
                            let flow = self.sleep_checked(Duration::from_millis(delay_ms));
                            if !matches!(flow, Flow::Continue) {
                                return flow;
                            }
                            continue;
                        }
                    }
                    let flow = self.wait_for_explorer_exit(pid);
                    if !matches!(flow, Flow::Continue) {
                        return flow;
                    }
                }
            }
        }
    }

    fn run(&mut self) {
        loop {
            let flow = self.monitor_loop();
            match flow {
                Flow::Quit => return,
                Flow::Disabled => {
                    // Idle until the user flips the switch back on.
                    loop {
                        match self.rx.recv() {
                            Ok(MonitorCommand::Enable) => {
                                self.enabled = true;
                                self.emit(StatusReport::looking_for_routine());
                                break;
                            }
                            Ok(MonitorCommand::Disable) => {}
                            Ok(MonitorCommand::Shutdown) | Err(_) => return,
                        }
                    }
                }
                Flow::Continue => {}
            }
        }
    }
}
