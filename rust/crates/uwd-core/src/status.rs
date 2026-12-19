use crate::i18n as loc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StatusKind {
    Starting,
    LookingForRoutine,
    Watching,
    Paused,
    Restoring,
    Restored,
    AlreadyRestored,
    RestoreFailed,
    ExplorerRestarted,
    Applied,
    AlreadyDisabled,
    ApplyFailed,
    MonitorError,
    ExplorerNotRunning,
    UnsupportedArchitecture,
    ExplorerExited,
    Shell32Missing,
    UnexpectedCodeRegion,
    Custom,
}

#[derive(Clone, Debug)]
pub struct StatusReport {
    pub kind: StatusKind,
    pub detail: String,
    pub process_id: u32,
}

impl StatusReport {
    fn new(kind: StatusKind, detail: String, process_id: u32) -> Self {
        Self {
            kind,
            detail,
            process_id,
        }
    }
    pub fn starting() -> Self { Self::new(StatusKind::Starting, String::new(), 0) }
    pub fn looking_for_routine() -> Self { Self::new(StatusKind::LookingForRoutine, String::new(), 0) }
    pub fn watching() -> Self { Self::new(StatusKind::Watching, String::new(), 0) }
    pub fn paused() -> Self { Self::new(StatusKind::Paused, String::new(), 0) }
    pub fn restoring() -> Self { Self::new(StatusKind::Restoring, String::new(), 0) }
    pub fn explorer_not_running() -> Self { Self::new(StatusKind::ExplorerNotRunning, String::new(), 0) }
    pub fn explorer_exited() -> Self { Self::new(StatusKind::ExplorerExited, String::new(), 0) }
    pub fn shell32_missing() -> Self { Self::new(StatusKind::Shell32Missing, String::new(), 0) }
    pub fn unexpected_code_region() -> Self { Self::new(StatusKind::UnexpectedCodeRegion, String::new(), 0) }
    pub fn explorer_restarted(pid: u32) -> Self {
        Self::new(StatusKind::ExplorerRestarted, String::new(), pid)
    }
    pub fn applied(pid: u32, detail: String) -> Self { Self::new(StatusKind::Applied, detail, pid) }
    pub fn already_disabled(pid: u32, detail: String) -> Self { Self::new(StatusKind::AlreadyDisabled, detail, pid) }
    pub fn apply_failed(detail: String) -> Self { Self::new(StatusKind::ApplyFailed, detail, 0) }
    pub fn restored(pid: u32, detail: String) -> Self { Self::new(StatusKind::Restored, detail, pid) }
    pub fn already_restored(pid: u32, detail: String) -> Self { Self::new(StatusKind::AlreadyRestored, detail, pid) }
    pub fn restore_failed(detail: String) -> Self { Self::new(StatusKind::RestoreFailed, detail, 0) }
    pub fn monitor_error(detail: String) -> Self { Self::new(StatusKind::MonitorError, detail, 0) }
    pub fn unsupported_architecture(arch: &str) -> Self {
        Self::new(StatusKind::UnsupportedArchitecture, arch.to_string(), 0)
    }
    pub fn custom(message: String) -> Self { Self::new(StatusKind::Custom, message, 0) }

    pub fn summary(&self) -> String {
        match self.kind {
            StatusKind::Starting => loc::t("StatusStarting").to_string(),
            StatusKind::LookingForRoutine => loc::t("StatusLookingForRoutine").to_string(),
            StatusKind::Watching => loc::t("StatusWatching").to_string(),
            StatusKind::Paused => loc::t("StatusPaused").to_string(),
            StatusKind::Restoring => loc::t("StatusRestoring").to_string(),
            StatusKind::Restored => loc::t("StatusRestoredSummary").to_string(),
            StatusKind::AlreadyRestored => loc::t("StatusAlreadyRestoredSummary").to_string(),
            StatusKind::RestoreFailed => loc::t("StatusRestoreFailedSummary").to_string(),
            StatusKind::ExplorerRestarted => {
                loc::tf("StatusExplorerRestarted", &[&self.process_id.to_string()])
            }
            StatusKind::Applied => loc::t("StatusAppliedSummary").to_string(),
            StatusKind::AlreadyDisabled => loc::t("StatusAlreadyDisabledSummary").to_string(),
            StatusKind::ApplyFailed => loc::t("StatusApplyFailedSummary").to_string(),
            StatusKind::MonitorError => loc::t("StatusMonitorErrorSummary").to_string(),
            StatusKind::ExplorerNotRunning => loc::t("StatusExplorerNotRunning").to_string(),
            StatusKind::UnsupportedArchitecture => {
                loc::tf("StatusUnsupportedArchitecture", &[&self.detail])
            }
            StatusKind::ExplorerExited => loc::t("StatusExplorerExited").to_string(),
            StatusKind::Shell32Missing => loc::t("StatusShell32Missing").to_string(),
            StatusKind::UnexpectedCodeRegion => loc::t("StatusUnexpectedCodeRegion").to_string(),
            StatusKind::Custom => self.detail.clone(),
        }
    }

    pub fn detail_text(&self) -> &str {
        match self.kind {
            StatusKind::Applied
            | StatusKind::AlreadyDisabled
            | StatusKind::ApplyFailed
            | StatusKind::MonitorError
            | StatusKind::Restored
            | StatusKind::AlreadyRestored
            | StatusKind::RestoreFailed => &self.detail,
            _ => "",
        }
    }

    pub fn headline_key(&self) -> &'static str {
        match self.kind {
            StatusKind::Starting
            | StatusKind::LookingForRoutine
            | StatusKind::Restoring
            | StatusKind::ExplorerRestarted
            | StatusKind::Watching => "HeroApplying",
            StatusKind::Applied | StatusKind::AlreadyDisabled => "HeroRemoved",
            StatusKind::Restored | StatusKind::AlreadyRestored | StatusKind::Paused => {
                "HeroRestored"
            }
            StatusKind::ExplorerNotRunning | StatusKind::ExplorerExited => "HeroWaiting",
            StatusKind::ApplyFailed
            | StatusKind::RestoreFailed
            | StatusKind::MonitorError
            | StatusKind::UnsupportedArchitecture
            | StatusKind::Shell32Missing
            | StatusKind::UnexpectedCodeRegion => "HeroFailed",
            _ => "HeroNotice",
        }
    }

    pub fn is_failure(&self) -> bool {
        self.headline_key() == "HeroFailed"
    }

    pub fn is_applied(&self) -> bool {
        matches!(self.kind, StatusKind::Applied | StatusKind::AlreadyDisabled)
    }
}
