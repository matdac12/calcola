//! What calcola keeps between runs: the sheet and the window's position. No
//! Windows code, so it is tested anywhere.
//!
//! Every file is written to a temporary file that then takes its place, so a
//! failed or interrupted save leaves the previous one whole.

use std::fs::{self, File, TryLockError};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::layout::Rect;

const SHEET: &str = "sheet.txt";
const PLACE: &str = "window.txt";

/// The saved folder, held by one copy of calcola at a time.
pub struct Store {
    dir: PathBuf,
    /// False when the sheet on disk must not be overwritten: it could not be
    /// read, or a damaged one could not be set aside.
    writable: bool,
    /// Locked while this copy runs.
    _lock: Option<File>,
}

pub enum Opened {
    /// The folder, and the saved text (empty if there is none).
    Ready(Store, String),
    /// Another copy of calcola has it.
    Busy,
}

/// Where the window was: its rectangle when not maximized.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub rect: Rect,
    pub maximized: bool,
    /// Always on top of other windows.
    pub on_top: bool,
}

pub fn open(dir: &Path) -> Opened {
    let made = fs::create_dir_all(dir);
    let lock = File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("lock"))
        .ok();
    // A file system without locks (some network folders) still gets saved to.
    if let Some(Err(TryLockError::WouldBlock)) = lock.as_ref().map(File::try_lock) {
        return Opened::Busy;
    }
    let (text, writable) = load(dir);
    let store = Store {
        dir: dir.to_path_buf(),
        writable: made.is_ok() && writable,
        _lock: lock,
    };
    Opened::Ready(store, text)
}

/// The saved text, and whether it is safe to save over the file.
fn load(dir: &Path) -> (String, bool) {
    let path = dir.join(SHEET);
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => return (String::new(), error.kind() == io::ErrorKind::NotFound),
    };
    match String::from_utf8(bytes) {
        // Zeros are what a power cut can leave, and no text box holds them.
        Ok(text) if !text.contains('\0') => {
            // Notepad may have added a byte order mark.
            let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
            (text.to_owned(), true)
        }
        _ => (String::new(), set_aside(dir, &path)),
    }
}

/// Renames a damaged file to the first free name, so that it is kept.
fn set_aside(dir: &Path, path: &Path) -> bool {
    (1..1000u32)
        .map(|n| dir.join(format!("sheet.damaged-{n}.txt")))
        .find(|aside| matches!(aside.try_exists(), Ok(false)))
        .is_some_and(|aside| fs::rename(path, aside).is_ok())
}

impl Store {
    pub fn save_text(&self, text: &str) -> io::Result<()> {
        if !self.writable {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        self.write(SHEET, "sheet.tmp", text.as_bytes())
    }

    pub fn load_place(&self) -> Option<Place> {
        parse_place(&fs::read_to_string(self.dir.join(PLACE)).ok()?)
    }

    pub fn save_place(&self, place: Place) -> io::Result<()> {
        self.write(PLACE, "window.tmp", format_place(place).as_bytes())
    }

    fn write(&self, name: &str, temp: &str, bytes: &[u8]) -> io::Result<()> {
        let temp = self.dir.join(temp);
        let mut file = File::create(&temp)?;
        file.write_all(bytes)?;
        // On the disk before it takes the old file's place.
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, self.dir.join(name))
    }
}

fn format_place(place: Place) -> String {
    let Rect { x, y, w, h } = place.rect;
    format!(
        "{x} {y} {w} {h} {} {}",
        u8::from(place.maximized),
        u8::from(place.on_top)
    )
}

fn parse_place(text: &str) -> Option<Place> {
    let mut numbers = text.split_whitespace().map(|n| n.parse::<i32>().ok());
    let mut next = || numbers.next().flatten();
    let rect = Rect {
        x: next()?,
        y: next()?,
        w: next()?,
        h: next()?,
    };
    let maximized = next()? == 1;
    // Not in a file written before the setting existed.
    let on_top = next() == Some(1);
    (rect.w > 0 && rect.h > 0).then_some(Place {
        rect,
        maximized,
        on_top,
    })
}

/// A window rectangle that can be reached on a monitor whose usable area is
/// `work`. It is left alone if at least `grip` pixels of its title bar show,
/// and otherwise moved, and shrunk if need be, to lie inside.
pub fn on_screen(window: Rect, work: Rect, grip: i32) -> Rect {
    let right = work.x.saturating_add(work.w);
    let bottom = work.y.saturating_add(work.h);
    let shows = window
        .x
        .saturating_add(window.w)
        .min(right)
        .saturating_sub(window.x.max(work.x));
    if shows >= grip && window.y >= work.y && window.y <= bottom.saturating_sub(grip) {
        return window;
    }
    let w = window.w.min(work.w).max(0);
    let h = window.h.min(work.h).max(0);
    Rect {
        x: window.x.min(right.saturating_sub(w)).max(work.x),
        y: window.y.min(bottom.saturating_sub(h)).max(work.y),
        w,
        h,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("calcola-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn ready(dir: &Path) -> (Store, String) {
        match open(dir) {
            Opened::Ready(store, text) => (store, text),
            Opened::Busy => panic!("busy"),
        }
    }

    #[test]
    fn the_text_survives_and_a_failed_save_keeps_the_previous_one() {
        let dir = folder("save");
        let (store, text) = ready(&dir);
        assert_eq!(text, "");
        store.save_text("1+1\r\n2 × 3").unwrap();
        store.save_text("second").unwrap();
        // A folder where the temp file goes makes the next save fail.
        fs::create_dir(dir.join("sheet.tmp")).unwrap();
        assert!(store.save_text("third").is_err());
        drop(store);
        assert_eq!(ready(&dir).1, "second");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_damaged_file_is_set_aside_not_overwritten() {
        let dir = folder("damaged");
        fs::create_dir_all(&dir).unwrap();
        for (bytes, kept) in [(&b"\xff\xfe1"[..], 1), (&[0u8; 8][..], 2)] {
            fs::write(dir.join("sheet.txt"), bytes).unwrap();
            let (store, text) = ready(&dir);
            assert_eq!(text, "");
            store.save_text("new").unwrap();
            let aside = dir.join(format!("sheet.damaged-{kept}.txt"));
            assert_eq!(fs::read(aside).unwrap(), bytes);
        }
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_second_copy_does_not_get_the_sheet() {
        let dir = folder("busy");
        let first = ready(&dir);
        assert!(matches!(open(&dir), Opened::Busy));
        drop(first);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_saved_position_comes_back_on_screen() {
        let work = Rect {
            x: 0,
            y: 0,
            w: 1920,
            h: 1040,
        };
        let seen = Rect {
            x: 1700,
            y: 100,
            w: 560,
            h: 520,
        };
        assert_eq!(on_screen(seen, work, 32), seen);
        for lost in [
            Rect { x: 3000, ..seen },
            Rect {
                x: -5000,
                y: -5000,
                ..seen
            },
            Rect { y: 1039, ..seen },
            Rect { y: -200, ..seen },
        ] {
            let r = on_screen(lost, work, 32);
            assert!(r.x >= 0 && r.y >= 0 && r.x + r.w <= 1920 && r.y + r.h <= 1040);
        }
        let huge = on_screen(
            Rect {
                x: 3000,
                y: 0,
                w: 4000,
                h: 3000,
            },
            work,
            32,
        );
        assert_eq!(huge, work);
        let place = Place {
            rect: seen,
            maximized: true,
            on_top: true,
        };
        assert_eq!(parse_place(&format_place(place)), Some(place));
        // A file from before "always on top" existed.
        assert_eq!(parse_place("1 2 3 4 1").map(|p| p.on_top), Some(false));
        assert_eq!(parse_place("1 2 0 5 0"), None);
        assert_eq!(parse_place("garbage"), None);
    }
}
