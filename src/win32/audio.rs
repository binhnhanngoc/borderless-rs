//! Windows Core Audio per-process volume/mute control
//! (MMDeviceEnumerator -> IMMDevice -> IAudioSessionManager2 -> IAudioSessionControl2 -> ISimpleAudioVolume).

#[cfg(windows)]
use windows::core::{Interface, GUID};
#[cfg(windows)]
use windows::Win32::Media::Audio::{
    eMultimedia, eRender, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator,
    ISimpleAudioVolume, MMDeviceEnumerator,
};
#[cfg(windows)]
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
};

#[cfg(windows)]
struct ComGuard(bool);

#[cfg(windows)]
impl ComGuard {
    fn init() -> Self {
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        Self(hr.is_ok())
    }
}

#[cfg(windows)]
impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

#[cfg(windows)]
fn with_session_volume<F, R>(pid: u32, f: F) -> Option<R>
where
    F: FnOnce(&ISimpleAudioVolume) -> Option<R>,
{
    if pid == 0 {
        return None;
    }
    let _com = ComGuard::init();
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = enumerator
            .GetDefaultAudioEndpoint(eRender, eMultimedia)
            .ok()?;
        let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None).ok()?;
        let session_enum = manager.GetSessionEnumerator().ok()?;
        let count = session_enum.GetCount().ok()?;

        for i in 0..count {
            if let Ok(control) = session_enum.GetSession(i) {
                if let Ok(control2) = control.cast::<IAudioSessionControl2>() {
                    if let Ok(session_pid) = control2.GetProcessId() {
                        if session_pid == pid {
                            if let Ok(volume) = control2.cast::<ISimpleAudioVolume>() {
                                return f(&volume);
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

#[cfg(windows)]
pub fn get_application_mute(pid: u32) -> Option<bool> {
    with_session_volume(pid, |vol| unsafe { vol.GetMute().ok().map(|b| b.as_bool()) })
}

#[cfg(not(windows))]
pub fn get_application_mute(_pid: u32) -> Option<bool> {
    None
}

#[cfg(windows)]
pub fn set_application_mute(pid: u32, mute: bool) {
    let _ = with_session_volume(pid, |vol| unsafe {
        let _ = vol.SetMute(mute, &GUID::zeroed());
        Some(())
    });
}

#[cfg(not(windows))]
pub fn set_application_mute(_pid: u32, _mute: bool) {}

pub fn is_muted(pid: u32) -> bool {
    get_application_mute(pid).unwrap_or(false)
}

pub fn mute_process(pid: u32) {
    if !is_muted(pid) {
        set_application_mute(pid, true);
    }
}

pub fn unmute_process(pid: u32) {
    if is_muted(pid) {
        set_application_mute(pid, false);
    }
}
