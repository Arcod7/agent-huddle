use crate::{act, Session};
use std::process::Command;

const ITERM: &str = r#"on run {dev, typed}
with timeout of 60 seconds
tell application id "com.googlecode.iterm2"
repeat with w in windows
repeat with t in tabs of w
repeat with s in sessions of t
if tty of s is dev then
if typed is "" then return contents of s
tell s to write text typed newline false
delay 0.15
tell s to write text return newline false
return "typed"
end if
end repeat
end repeat
end repeat
end tell
end timeout
error "its tab was not found"
end run"#;

const TERMINAL: &str = r#"on run {dev, typed}
with timeout of 60 seconds
tell application "Terminal"
repeat with w in windows
repeat with t in tabs of w
if tty of t is dev then
if typed is "" then return (history of t) as text
do script typed in t
return "typed"
end if
end repeat
end repeat
end tell
end timeout
error "its tab was not found"
end run"#;

const APPS: [(&str, &str, &str); 2] = [("iTerm.app", "iterm:", ITERM), ("Apple_Terminal", "terminal:", TERMINAL)];

pub fn pane(s: &Session) -> Option<String> {
    if s.tmux_pane.is_some() || s.voice.is_some() || s.agent.is_some() {
        return None;
    }
    let (_, prefix, _) = APPS.iter().find(|(app, ..)| s.term_program.as_deref() == Some(app))?;
    s.ppid.map(|p| format!("{prefix}{p}"))
}

fn parse(pane: &str) -> Option<(&'static str, u64)> {
    APPS.iter().find_map(|(_, prefix, script)| Some((*script, pane.strip_prefix(prefix)?.parse().ok()?)))
}

pub fn owns(pane: &str) -> bool {
    parse(pane).is_some()
}

fn explain(e: &str) -> String {
    if e.contains("-1743") {
        return "macOS blocks typing into this terminal: allow huddled in System Settings > Privacy & Security > Automation".into();
    }
    let e = e.split_once("execution error: ").map_or(e, |(_, m)| m);
    e.rsplit_once(" (-").map_or(e, |(m, _)| m).into()
}

fn run(script: &str, dev: &str, typed: &str) -> Result<String, String> {
    act::run(Command::new("osascript").args(["-e", script, "--", dev, typed])).map_err(|e| explain(&e))
}

fn device(ppid: u64) -> Result<String, String> {
    let gone = "the agent is not running in its terminal any more";
    let pid = act::agent_pid(ppid, act::parent_of, act::proc_comm).ok_or(gone)?;
    let tty = act::run(Command::new("ps").args(["-o", "tty=", "-p", &pid.to_string()])).map_err(|_| gone)?;
    if tty.starts_with("ttys") { Ok(format!("/dev/{tty}")) } else { Err(gone.into()) }
}

fn keys(text: &str) -> String {
    if text.contains('\n') { format!("\x1b[200~{text}\x1b[201~") } else { text.into() }
}

pub fn send(pane: &str, text: &str) -> Result<(), String> {
    let text = act::clean_reply(text)?;
    let (script, ppid) = parse(pane).ok_or("bad terminal pane")?;
    let dev = device(ppid)?;
    if !act::input_box(&run(script, &dev, "")?) {
        return Err(act::NO_PROMPT.into());
    }
    run(script, &dev, &keys(&text)).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_claude_in_iterm_or_terminal_outside_tmux_is_typed_into() {
        let mut s = Session::new("a", 0);
        (s.term_program, s.ppid) = (Some("iTerm.app".into()), Some(42));
        assert_eq!(pane(&s).as_deref(), Some("iterm:42"));
        s.term_program = Some("Apple_Terminal".into());
        assert_eq!(pane(&s).as_deref(), Some("terminal:42"));
        for change in [
            |s: &mut Session| s.tmux_pane = Some("%1".into()),
            |s: &mut Session| s.voice = Some("jarvis".into()),
            |s: &mut Session| s.agent = Some("codex".into()),
            |s: &mut Session| s.term_program = Some("vscode".into()),
            |s: &mut Session| s.ppid = None,
        ] {
            let mut t = s.clone();
            change(&mut t);
            assert_eq!(pane(&t), None);
        }
    }

    #[test]
    fn a_pane_whose_agent_is_gone_gets_no_keys() {
        assert!(send("iterm:1", "rm -rf x").is_err());
        assert!(send("terminal:1", "rm -rf x").is_err());
        assert!(!owns("%1"));
        assert!(!owns("iterm:x"));
    }

    #[test]
    fn line_breaks_go_in_as_one_paste() {
        assert_eq!(keys("one"), "one");
        assert_eq!(keys("one\ntwo"), "\x1b[200~one\ntwo\x1b[201~");
    }

    #[test]
    fn errors_say_what_to_do() {
        assert!(explain("12:3: execution error: Not authorized to send Apple events to iTerm. (-1743)").contains("Automation"));
        assert_eq!(explain("12:3: execution error: its tab was not found (-2700)"), "its tab was not found");
    }

    #[test]
    #[ignore]
    fn send_real() {
        send(&std::env::var("HUDDLE_TEST_PANE").expect("pane"), &std::env::var("HUDDLE_TEST_TEXT").expect("text")).unwrap();
    }
}
