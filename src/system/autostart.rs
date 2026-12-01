use crate::system::AppEnvironment;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

/// Windows startup task management for BorderlessRS.
pub struct AutoStart;

impl AutoStart {
    pub const TASK_NAME: &'static str = "BorderlessRS";

    fn legacy_shortcut_path() -> Option<PathBuf> {
        let appdata = dirs::config_dir()?;
        Some(
            appdata
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs")
                .join("Startup")
                .join("BorderlessRS.lnk"),
        )
    }

    pub fn delete_legacy_shortcut() -> bool {
        if let Some(path) = Self::legacy_shortcut_path() {
            if path.exists() {
                return fs::remove_file(path).is_ok();
            }
        }
        false
    }

    pub fn setup(enable: bool, args: &str) -> Result<(), String> {
        Self::delete_legacy_shortcut();
        if enable {
            Self::create_task(args)
        } else {
            Self::delete_task()
        }
    }

    fn delete_task() -> Result<(), String> {
        #[cfg(windows)]
        {
            let _ = Command::new("schtasks.exe")
                .args(["/Delete", "/TN", Self::TASK_NAME, "/F"])
                .output();
            Ok(())
        }
        #[cfg(not(windows))]
        {
            Ok(())
        }
    }

    fn create_task(args: &str) -> Result<(), String> {
        #[cfg(windows)]
        {
            let exe = AppEnvironment::exe_path();
            let exe_str = xml_escape(&exe.to_string_lossy());
            let args_str = xml_escape(args);

            // Create a logon task with a 10s delay, HighestAvailable privileges, and battery-safe settings.
            let xml = format!(
                r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Author>BorderlessRS</Author>
    <Description>Starts BorderlessRS when booting.</Description>
  </RegistrationInfo>
  <Triggers>
    <LogonTrigger>
      <Enabled>true</Enabled>
      <Delay>PT10S</Delay>
    </LogonTrigger>
  </Triggers>
  <Principals>
    <Principal id="Author">
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>HighestAvailable</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>true</AllowHardTerminate>
    <StartWhenAvailable>false</StartWhenAvailable>
    <RunOnlyIfNetworkAvailable>false</RunOnlyIfNetworkAvailable>
    <AllowStartOnDemand>true</AllowStartOnDemand>
    <Enabled>true</Enabled>
    <Hidden>false</Hidden>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{exe_str}</Command>
      <Arguments>{args_str}</Arguments>
    </Exec>
  </Actions>
</Task>"#
            );

            let tmp_xml = std::env::temp_dir().join("borderless_rs_task.xml");
            // UTF-16LE with BOM for schtasks /XML compatibility
            let mut utf16_bytes = Vec::with_capacity(2 + xml.len() * 2);
            utf16_bytes.extend_from_slice(&[0xFF, 0xFE]);
            for code_unit in xml.encode_utf16() {
                utf16_bytes.extend_from_slice(&code_unit.to_le_bytes());
            }
            fs::write(&tmp_xml, &utf16_bytes).map_err(|e| e.to_string())?;

            let output = Command::new("schtasks.exe")
                .args([
                    "/Create",
                    "/TN",
                    Self::TASK_NAME,
                    "/XML",
                    &tmp_xml.to_string_lossy(),
                    "/F",
                ])
                .output();
            let _ = fs::remove_file(&tmp_xml);

            match output {
                Ok(out) if out.status.success() => Ok(()),
                Ok(out) => Err(String::from_utf8_lossy(&out.stderr).trim().to_string()),
                Err(e) => Err(e.to_string()),
            }
        }
        #[cfg(not(windows))]
        {
            let _ = args;
            Ok(())
        }
    }
}

#[cfg(windows)]
fn xml_escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
