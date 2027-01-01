//! The command line, and what a toggle does. No Windows code, so it is tested
//! anywhere.

/// What `calcola.exe` was started for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// No argument, or one that is not known: show calcola.
    Show,
    /// `toggle`: show calcola, or hide it if it is in front.
    Toggle,
    /// `quit`: end the running calcola.
    Quit,
}

pub fn parse(argument: Option<&str>) -> Command {
    match argument {
        Some("toggle") => Command::Toggle,
        Some("quit") => Command::Quit,
        _ => Command::Show,
    }
}

/// The window as a toggle finds it.
#[derive(Clone, Copy, Debug)]
pub struct Seen {
    pub visible: bool,
    pub minimized: bool,
    /// It was the window in use when the key or the tray icon was pressed.
    pub in_front: bool,
    /// Its "could not be saved" question is open.
    pub asking: bool,
}

/// Whether a toggle hides the window; otherwise it shows it.
pub fn toggle_hides(seen: Seen) -> bool {
    seen.visible && !seen.minimized && seen.in_front && !seen.asking
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments() {
        assert_eq!(parse(None), Command::Show);
        assert_eq!(parse(Some("toggle")), Command::Toggle);
        assert_eq!(parse(Some("quit")), Command::Quit);
        assert_eq!(parse(Some("--other")), Command::Show);
    }

    #[test]
    fn a_toggle_hides_only_a_window_in_use() {
        let front = Seen {
            visible: true,
            minimized: false,
            in_front: true,
            asking: false,
        };
        assert!(toggle_hides(front));
        for seen in [
            Seen {
                visible: false,
                ..front
            },
            Seen {
                minimized: true,
                ..front
            },
            Seen {
                in_front: false,
                ..front
            },
            Seen {
                asking: true,
                ..front
            },
        ] {
            assert!(!toggle_hides(seen), "{seen:?}");
        }
    }
}
