//! Minimal Task Scheduler (COM) wrapper used for the early sign-in startup
//! task. Keeping this in-process avoids spawning `schtasks.exe` (which can be
//! blocked by security policies and flashes a console window).

use std::path::Path;

use windows::core::{BSTR, VARIANT};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::System::TaskScheduler::{
    ITaskFolder, ITaskService, TaskScheduler, TASK_CREATE_OR_UPDATE, TASK_LOGON_NONE,
};

use crate::winutil::os_error;

/// Path of the per-user logon task in the Task Scheduler root folder.
pub const TASK_PATH: &str = r"\UWD3";
const TASK_NAME: &str = "UWD3";
const HRESULT_FILE_NOT_FOUND: i32 = 0x8007_0002u32 as i32;

struct ComGuard {
    uninitialize: bool,
}

impl ComGuard {
    fn new() -> Self {
        // S_OK / S_FALSE both require a matching CoUninitialize; if the thread
        // was already initialized with another apartment model we simply use
        // the existing apartment.
        let uninitialize = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        ComGuard { uninitialize }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.uninitialize {
            unsafe {
                CoUninitialize();
            }
        }
    }
}

fn connect() -> Result<ITaskService, String> {
    unsafe {
        let service: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)
            .map_err(|e| format!("Task Scheduler COM create failed: {e}"))?;
        let empty = VARIANT::default();
        service
            .Connect(&empty, &empty, &empty, &empty)
            .map_err(|e| format!("Task Scheduler COM connect failed: {e}"))?;
        Ok(service)
    }
}

fn root_folder(service: &ITaskService) -> Result<ITaskFolder, String> {
    unsafe {
        service
            .GetFolder(&BSTR::from("\\"))
            .map_err(|e| format!("Task Scheduler root folder unavailable: {e}"))
    }
}

/// Registers (or updates) the `\UWD3` task from its XML definition.
pub fn register(xml: &str) -> Result<(), String> {
    let _com = ComGuard::new();
    let service = connect()?;
    let folder = root_folder(&service)?;
    let path = BSTR::from(TASK_PATH);
    let xml = BSTR::from(xml);
    let empty = VARIANT::default();
    unsafe {
        folder
            .RegisterTask(
                &path,
                &xml,
                TASK_CREATE_OR_UPDATE.0,
                &empty,
                &empty,
                TASK_LOGON_NONE,
                &empty,
            )
            .map(|_| ())
            .map_err(|e| format!("Task Scheduler register failed: {e}"))
    }
}

/// Deletes the `\UWD3` task. A missing task counts as success.
pub fn delete() -> Result<(), String> {
    let _com = ComGuard::new();
    let service = connect()?;
    let folder = root_folder(&service)?;
    let path = BSTR::from(TASK_PATH);
    match unsafe { folder.DeleteTask(&path, 0) } {
        Ok(()) => Ok(()),
        Err(err) if err.code().0 == HRESULT_FILE_NOT_FOUND => Ok(()),
        Err(err) => Err(format!(
            "Task Scheduler delete failed: {}",
            os_error(err.code().0 as u32)
        )),
    }
}

/// Returns true when the `\UWD3` task is currently registered.
pub fn exists() -> bool {
    let _com = ComGuard::new();
    let Ok(service) = connect() else {
        return false;
    };
    let Ok(folder) = root_folder(&service) else {
        return false;
    };
    let path = BSTR::from(TASK_PATH);
    let result = unsafe { folder.GetTask(&path) };
    let exists = result.is_ok();
    exists
}

/// Returns the registered task XML (used by diagnostics / CLI).
pub fn registered_xml() -> Result<String, String> {
    let _com = ComGuard::new();
    let service = connect()?;
    let folder = root_folder(&service)?;
    let path = BSTR::from(TASK_PATH);
    let task = unsafe { folder.GetTask(&path) }.map_err(|e| format!("Task not found: {e}"))?;
    let xml = unsafe { task.Xml() }.map_err(|e| format!("Task XML unavailable: {e}"))?;
    Ok(xml.to_string())
}

/// Name used by the Task Scheduler UI (`\UWD3`).
pub fn task_name() -> &'static str {
    TASK_NAME
}

fn current_user() -> Result<String, String> {
    let name = std::env::var("USERNAME")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| "Could not determine the current user name.".to_string())?;
    match std::env::var("USERDOMAIN").ok().filter(|s| !s.trim().is_empty()) {
        Some(domain) => Ok(format!("{domain}\\{name}")),
        None => Ok(name),
    }
}

fn xml_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Builds the Task Scheduler XML for the early sign-in task: a logon trigger
/// for the current user with no delay, interactive token (same desktop session
/// as Explorer, no elevation), unlimited run time, and above-normal priority
/// so the patch is applied as soon as the shell window exists.
pub fn build_logon_xml(executable: &Path) -> Result<String, String> {
    let user = xml_escape(&current_user()?);
    // Task Scheduler resolves the action path at launch time and expects native
    // backslashes; normalize in case a caller passes a slash-separated path.
    let exe_text = executable.to_string_lossy().replace('/', "\\");
    let command = xml_escape(&exe_text);
    Ok(format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>Universal Watermark Disabler 3 - early sign-in startup (background)</Description>
    <URI>{task_path}</URI>
  </RegistrationInfo>
  <Triggers>
    <LogonTrigger>
      <Enabled>true</Enabled>
      <UserId>{user}</UserId>
    </LogonTrigger>
  </Triggers>
  <Principals>
    <Principal id="Author">
      <UserId>{user}</UserId>
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>LeastPrivilege</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>true</AllowHardTerminate>
    <StartWhenAvailable>true</StartWhenAvailable>
    <RunOnlyIfNetworkAvailable>false</RunOnlyIfNetworkAvailable>
    <IdleSettings>
      <StopOnIdleEnd>false</StopOnIdleEnd>
      <RestartOnIdle>false</RestartOnIdle>
    </IdleSettings>
    <AllowStartOnDemand>true</AllowStartOnDemand>
    <Enabled>true</Enabled>
    <Hidden>false</Hidden>
    <RunOnlyIfIdle>false</RunOnlyIfIdle>
    <WakeToRun>false</WakeToRun>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>3</Priority>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{command}</Command>
      <Arguments>--background</Arguments>
    </Exec>
  </Actions>
</Task>
"#,
        task_path = TASK_PATH,
        user = user,
        command = command,
    ))
}
