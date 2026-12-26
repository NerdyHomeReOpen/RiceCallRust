//! Starts the program when the user signs in to the computer, if they want that.
//!
//! macOS reads a file in `~/Library/LaunchAgents`, Linux one in `~/.config/autostart`, and Windows a value in the registry.

use std::io;

const NAME: &str = "RiceCallRust";

/// How the program is started: its path, and the same arguments as now.
type Line = Vec<String>;

pub struct Autostart {
    place: system::Place,
}

impl Autostart {
    pub fn of_system() -> Option<Self> {
        Some(Self { place: system::place()? })
    }

    pub fn is_on(&self) -> bool {
        system::is_on(&self.place)
    }

    pub fn turn(&self, is_on: bool, line: &Line) -> io::Result<()> {
        if is_on {
            system::turn_on(&self.place, line)
        } else if self.is_on() {
            system::turn_off(&self.place)
        } else {
            Ok(())
        }
    }
}

/// What the program was started with.
pub fn own_line() -> Option<Line> {
    let program = std::env::current_exe().ok()?.into_os_string().into_string().ok()?;
    Some(std::iter::once(program).chain(std::env::args().skip(1)).collect())
}

#[cfg(unix)]
mod system {
    //! One file, which the desktop looks for when the user signs in.

    use std::{env, fs, io, path::PathBuf};

    use super::{Line, NAME};

    pub type Place = PathBuf;

    #[cfg(target_os = "macos")]
    pub fn place() -> Option<Place> {
        Some(env::home_dir()?.join("Library/LaunchAgents").join(format!("{NAME}.plist")))
    }

    #[cfg(not(target_os = "macos"))]
    pub fn place() -> Option<Place> {
        let settings = env::var_os("XDG_CONFIG_HOME").filter(|folder| !folder.is_empty()).map(PathBuf::from).or_else(|| Some(env::home_dir()?.join(".config")))?;
        Some(settings.join("autostart").join(format!("{NAME}.desktop")))
    }

    pub fn is_on(place: &Place) -> bool {
        place.exists()
    }

    pub fn turn_on(place: &Place, line: &Line) -> io::Result<()> {
        fs::create_dir_all(place.parent().ok_or(io::ErrorKind::NotFound)?)?;
        fs::write(place, content(line))
    }

    pub fn turn_off(place: &Place) -> io::Result<()> {
        fs::remove_file(place)
    }

    #[cfg(target_os = "macos")]
    fn content(line: &Line) -> String {
        let arguments: String = line.iter().map(|part| format!("        <string>{}</string>\n", crate::text::html::escape(part))).collect();
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{NAME}</string>
    <key>ProgramArguments</key>
    <array>
{arguments}    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>ProcessType</key>
    <string>Interactive</string>
</dict>
</plist>
"#
        )
    }

    #[cfg(not(target_os = "macos"))]
    fn content(line: &Line) -> String {
        format!("[Desktop Entry]\nType=Application\nName={NAME}\nExec={}\n", super::desktop_command(line))
    }
}

#[cfg(windows)]
mod system {
    //! A value under the key that Windows reads when the user signs in.

    use std::io;

    use windows::{
        Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW},
        core::{HSTRING, PCWSTR, w},
    };

    use super::{Line, NAME};

    /// The name of the value.
    pub type Place = HSTRING;

    const KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");

    pub fn place() -> Option<Place> {
        Some(NAME.into())
    }

    pub fn is_on(place: &Place) -> bool {
        // SAFETY: only asks whether the value is there.
        unsafe { RegGetValueW(HKEY_CURRENT_USER, KEY, place, RRF_RT_REG_SZ, None, None, None) }.is_ok()
    }

    pub fn turn_on(place: &Place, line: &Line) -> io::Result<()> {
        let text: Vec<u16> = super::windows_command(line).encode_utf16().chain([0]).collect();
        // SAFETY: the text lives until the call returns, and its length is given in bytes.
        unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, KEY, place, REG_SZ.0, Some(text.as_ptr().cast()), size_of_val(&text[..]) as u32) }.ok().map_err(io::Error::from)
    }

    pub fn turn_off(place: &Place) -> io::Result<()> {
        // SAFETY: nothing is handed over but names.
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, KEY, place) }.ok().map_err(io::Error::from)
    }
}

/// The line as Windows takes it apart again. A path cannot have quotation marks there.
#[cfg(any(test, windows))]
fn windows_command(line: &Line) -> String {
    line.iter().map(|part| format!("\"{part}\"")).collect::<Vec<_>>().join(" ")
}

/// The line as the rules of desktop entries want it: signs with a meaning are escaped once for the line and once for the file.
#[cfg(any(test, all(unix, not(target_os = "macos"))))]
fn desktop_command(line: &Line) -> String {
    let quoted = |part: &String| {
        let escaped: String = part
            .chars()
            .map(|c| match c {
                '\\' => r"\\\\".to_owned(),
                '"' | '`' | '$' => format!(r"\\{c}"),
                '%' => "%%".to_owned(),
                _ => c.to_string(),
            })
            .collect();
        format!("\"{escaped}\"")
    };
    line.iter().map(quoted).collect::<Vec<_>>().join(" ")
}

#[cfg(all(test, unix))]
mod tests {
    use std::fs;

    use super::*;

    fn line() -> Line {
        ["/Applications/Rice & \"Call\"/rice call", "--server", "http://localhost:4500"].map(str::to_owned).into()
    }

    fn in_new_folder(name: &str) -> (std::path::PathBuf, Autostart) {
        let folder = std::env::temp_dir().join(format!("ricecall-rust-{name}-{}", std::process::id()));
        // The folder is not there on a new computer.
        let place = folder.join("new").join("RiceCallRust.start");
        (folder, Autostart { place })
    }

    #[test]
    fn it_can_be_turned_on_and_off() {
        let (folder, autostart) = in_new_folder("autostart");
        assert!(!autostart.is_on());
        autostart.turn(false, &line()).unwrap();
        for _ in 0..2 {
            autostart.turn(true, &line()).unwrap();
            assert!(autostart.is_on());
        }
        autostart.turn(false, &line()).unwrap();
        assert!(!autostart.is_on());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_path_with_strange_signs_stays_one_part() {
        assert_eq!(windows_command(&line()[1..].to_vec()), r#""--server" "http://localhost:4500""#);
        assert_eq!(desktop_command(&vec!["/a b/100%".to_owned(), r#"$x"\"#.to_owned()]), r#""/a b/100%%" "\\$x\\"\\\\""#);
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn macos_reads_the_program_and_its_arguments() {
        let (folder, autostart) = in_new_folder("launch-agent");
        autostart.turn(true, &line()).unwrap();
        // The tool of the system that reads such files.
        let read = |key: &str| {
            let output = std::process::Command::new("/usr/bin/plutil").args(["-extract", key, "raw", "-o", "-"]).arg(&autostart.place).output().unwrap();
            String::from_utf8(output.stdout).unwrap().trim_end().to_owned()
        };
        let arguments: Line = (0..3).map(|index| read(&format!("ProgramArguments.{index}"))).collect();
        let (at_login, label) = (read("RunAtLoad"), read("Label"));
        fs::remove_dir_all(folder).unwrap();
        assert_eq!(arguments, line());
        assert_eq!((at_login.as_str(), label.as_str()), ("true", "RiceCallRust"));
    }
}
