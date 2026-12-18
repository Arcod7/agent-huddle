use std::os::windows::process::CommandExt;
use std::process::Command;
use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
use windows_sys::Win32::System::Threading::{CREATE_NEW_CONSOLE, CREATE_NO_WINDOW};

fn process(pid: u64) -> Option<(u64, String)> {
    let mut e: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
    let mut found = None;
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut more = Process32FirstW(snap, &mut e);
        while more != 0 {
            if u64::from(e.th32ProcessID) == pid {
                let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
                let name = String::from_utf16_lossy(&e.szExeFile[..n]).to_lowercase();
                found = Some((e.th32ParentProcessID.into(), name.trim_end_matches(".exe").to_string()));
                break;
            }
            more = Process32NextW(snap, &mut e);
        }
        CloseHandle(snap);
    }
    found
}

pub fn parent_of(pid: u64) -> Option<u64> {
    process(pid).map(|p| p.0)
}

pub fn proc_comm(pid: u64) -> Option<String> {
    process(pid).map(|p| p.1)
}

pub fn quiet(c: &mut Command) -> &mut Command {
    c.creation_flags(CREATE_NO_WINDOW)
}

pub fn console(cwd: &str, argv: &[&str]) -> Result<(), String> {
    Command::new(argv[0]).args(&argv[1..]).current_dir(cwd).creation_flags(CREATE_NEW_CONSOLE).spawn().map(drop).map_err(|e| format!("{}: {e}", argv[0]))
}

fn powershell(script: &str, vars: &[(&str, &str)]) -> Command {
    let mut c = Command::new("powershell");
    c.args(["-NoProfile", "-NonInteractive", "-Command", script]).envs(vars.iter().copied());
    quiet(&mut c);
    c
}

pub fn notify(title: &str, body: &str) -> Command {
    powershell(
        "$n = [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]; \
         $x = $n::GetTemplateContent('ToastText02'); $t = $x.GetElementsByTagName('text'); \
         $null = $t.Item(0).AppendChild($x.CreateTextNode($env:HUDDLE_TITLE)); $null = $t.Item(1).AppendChild($x.CreateTextNode($env:HUDDLE_BODY)); \
         $n::CreateToastNotifier('{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\WindowsPowerShell\\v1.0\\powershell.exe').Show([Windows.UI.Notifications.ToastNotification, Windows.UI.Notifications, ContentType = WindowsRuntime]::new($x))",
        &[("HUDDLE_TITLE", title), ("HUDDLE_BODY", body)],
    )
}

pub fn play(file: &str, volume: f32) -> Command {
    powershell(
        "$p = [Windows.Media.Playback.MediaPlayer, Windows.Media, ContentType = WindowsRuntime]::new(); \
         $p.Volume = [double]::Parse($env:HUDDLE_VOLUME, [cultureinfo]::InvariantCulture); \
         $p.Source = [Windows.Media.Core.MediaSource, Windows.Media, ContentType = WindowsRuntime]::CreateFromUri([uri]$env:HUDDLE_SOUND); \
         $p.Play(); Start-Sleep 1; while ($p.PlaybackSession.PlaybackState -eq 'Playing') { Start-Sleep 1 }",
        &[("HUDDLE_SOUND", file), ("HUDDLE_VOLUME", &volume.to_string())],
    )
}

pub fn random(b: &mut [u8]) -> std::io::Result<()> {
    use windows_sys::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};
    match unsafe { BCryptGenRandom(std::ptr::null_mut(), b.as_mut_ptr(), b.len() as u32, BCRYPT_USE_SYSTEM_PREFERRED_RNG) } {
        0 => Ok(()),
        e => Err(std::io::Error::other(format!("BCryptGenRandom: {e:#x}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_its_own_parent_and_name() {
        let me = u64::from(std::process::id());
        assert!(proc_comm(me).unwrap().starts_with("huddle_core"));
        assert!(proc_comm(parent_of(me).unwrap()).is_some());
        assert_eq!(parent_of(u64::MAX), None);
    }
}
