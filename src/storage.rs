//! What the program remembers after it is closed: settings, themes and language, in one JSON file.
//!
//! The folder is the program's own (`RiceCallRust`); it never touches the files of the RiceCall App.

use std::{env, fs, io::{self, Write}, path::PathBuf};

use serde_json::{Map, Value, json};

use crate::{
    assets,
    theme::{self, Header, Theme},
};

#[cfg(test)]
thread_local! {
    /// The folder a test uses.
    pub static TEST_FOLDER: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// The folder of the program, which may not be there yet.
pub fn folder() -> Option<PathBuf> {
    #[cfg(test)]
    if let Some(folder) = TEST_FOLDER.with_borrow(Clone::clone) {
        return Some(folder);
    }
    let var = |name: &str| env::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from);
    // For trying things without changing the real settings.
    if let Some(folder) = var("RICECALL_RUST_DATA") {
        return Some(folder);
    }
    let base = if cfg!(target_os = "macos") {
        env::home_dir()?.join("Library/Application Support")
    } else if cfg!(windows) {
        var("APPDATA")?
    } else {
        var("XDG_CONFIG_HOME").or_else(|| Some(env::home_dir()?.join(".config")))?
    };
    Some(base.join("RiceCallRust"))
}

pub fn load() -> Value {
    let text = folder().and_then(|folder| fs::read(folder.join("settings.json")).ok()).unwrap_or_default();
    serde_json::from_slice(&text).unwrap_or(Value::Null)
}

/// Writes a new file first, so that a crash in between leaves the old settings whole.
pub fn save(value: &Value) -> io::Result<()> {
    let folder = folder().ok_or(io::ErrorKind::NotFound)?;
    fs::create_dir_all(&folder)?;
    let new = folder.join("settings.json.new");
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    // The login is in this file, so on a shared computer it is only for its user. Windows does this by the folder.
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(&new)?.write_all(&serde_json::to_vec_pretty(value)?)?;
    fs::rename(new, folder.join("settings.json"))
}

fn picture_path(name: &str) -> Option<PathBuf> {
    let id = name.strip_prefix(assets::OWN_PREFIX)?;
    let is_plain = !id.is_empty() && id.chars().all(|c| c.is_ascii_hexdigit());
    is_plain.then(folder).flatten().map(|folder| folder.join("pictures").join(format!("{id}.png")))
}

/// Keeps a picture the user chose, under the name it has in [`assets`].
fn save_picture(name: &str) {
    let (Some(path), Some(pixels)) = (picture_path(name), assets::pixels(name)) else { return };
    if !path.exists()
        && let Err(error) = fs::create_dir_all(path.parent().unwrap()).map_err(image::ImageError::IoError).and_then(|()| pixels.save(&path))
    {
        eprintln!("the picture was not saved: {error}");
    }
}

pub fn load_picture(name: &str) -> Option<image::RgbaImage> {
    assets::decode(&fs::read(picture_path(name)?).ok()?)
}

pub fn color_text(color: eframe::egui::Color32) -> String {
    let [r, g, b, _] = color.to_array();
    format!("#{r:02x}{g:02x}{b:02x}")
}

pub fn theme_to_json(theme: &Theme) -> Value {
    let header = match &theme.header {
        Header::Plain => Value::Null,
        Header::Image(name) => {
            save_picture(name);
            json!(name)
        }
        Header::Gradient(top, bottom) => json!([color_text(*top), color_text(*bottom)]),
    };
    json!({ "main": color_text(theme.main), "secondary": color_text(theme.secondary), "header": header })
}

pub fn theme_from_json(value: &Value) -> Option<Theme> {
    let color = |value: &Value| value.as_str().and_then(theme::hex);
    let header = match &value["header"] {
        Value::String(name) => {
            // The pictures of the themes had another type up to 0.5.1.
            let name = name.strip_suffix(".svg").map_or(name.clone(), |stem| format!("{stem}.jpg"));
            Header::Image(assets::pixels(&name).is_some().then_some(name)?)
        }
        Value::Array(colors) => Header::Gradient(color(colors.first()?)?, color(colors.get(1)?)?),
        _ => Header::Plain,
    };
    Some(Theme { main: color(&value["main"])?, secondary: color(&value["secondary"])?, header })
}

/// The entries of an object, or nothing when `value` is something else.
pub fn entries(value: &Value) -> impl Iterator<Item = (&String, &Value)> {
    static EMPTY: std::sync::LazyLock<Map<String, Value>> = std::sync::LazyLock::new(Map::new);
    value.as_object().unwrap_or(&EMPTY).iter()
}

#[cfg(test)]
mod tests {
    use eframe::egui::Color32;

    use super::*;

    #[test]
    fn a_theme_survives_the_file() {
        for header in [Header::Plain, Header::Image("skin/img_love.jpg".into()), Header::Gradient(theme::rgb(0x91b719), theme::rgb(0x729714))] {
            let theme = Theme { main: theme::rgb(0x91b719), secondary: Color32::WHITE, header };
            assert!(theme_from_json(&theme_to_json(&theme)) == Some(theme));
        }
        // Up to 0.5.1 the pictures of the themes were drawings.
        let old = theme_from_json(&json!({ "main": "#aa7a52", "secondary": "#000000", "header": "skin/img_love.svg" }));
        assert!(old.unwrap().header == Header::Image("skin/img_love.jpg".into()));
        assert!(theme_from_json(&json!({ "main": "#123456", "secondary": "#ffffff", "header": "own/12ab" })).is_none());
        assert!(theme_from_json(&Value::Null).is_none());
    }

    /// The login is in the file.
    #[test]
    #[cfg(unix)]
    fn other_users_cannot_read_the_file() {
        use std::os::unix::fs::PermissionsExt;
        let folder = std::env::temp_dir().join(format!("ricecall-rust-mode-{}", std::process::id()));
        TEST_FOLDER.set(Some(folder.clone()));
        save(&json!({})).unwrap();
        let mode = fs::metadata(folder.join("settings.json")).unwrap().permissions().mode();
        fs::remove_dir_all(folder).unwrap();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn a_picture_name_cannot_leave_the_folder() {
        assert!(picture_path("own/../../x").is_none());
        assert!(picture_path("skin/a.svg").is_none());
        assert!(picture_path("own/12ab").is_some_and(|path| path.ends_with("pictures/12ab.png")));
    }
}
