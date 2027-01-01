//! Customizable in-app keyboard shortcuts stored in `Extras::keybinds`.
use crate::model::Extras;
use rust_glass::{
    context::Context,
    input::{Key, Modifiers},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ShortcutAction {
    PlayPause,
    PreviousTrack,
    NextTrack,
    SeekBack,
    SeekForward,
    Shuffle,
    Repeat,
    VolumeUp,
    VolumeDown,
    Mute,
    Search,
    FindInPage,
    JumpToCurrent,
    History,
    Undo,
    Lyrics,
    Queue,
    MiniPlayer,
    FloatingLyrics,
    FullScreen,
}

impl ShortcutAction {
    pub const ALL: [Self; 20] = [
        Self::PlayPause,
        Self::PreviousTrack,
        Self::NextTrack,
        Self::SeekBack,
        Self::SeekForward,
        Self::Shuffle,
        Self::Repeat,
        Self::VolumeUp,
        Self::VolumeDown,
        Self::Mute,
        Self::Search,
        Self::FindInPage,
        Self::JumpToCurrent,
        Self::History,
        Self::Undo,
        Self::Lyrics,
        Self::Queue,
        Self::MiniPlayer,
        Self::FloatingLyrics,
        Self::FullScreen,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::PlayPause => "Play or pause",
            Self::PreviousTrack => "Previous song",
            Self::NextTrack => "Next song",
            Self::SeekBack => "Seek back 5 seconds",
            Self::SeekForward => "Seek ahead 5 seconds",
            Self::Shuffle => "Shuffle",
            Self::Repeat => "Repeat",
            Self::VolumeUp => "Volume up",
            Self::VolumeDown => "Volume down",
            Self::Mute => "Mute",
            Self::Search => "Search",
            Self::FindInPage => "Find in page",
            Self::JumpToCurrent => "Jump to current song",
            Self::History => "Listening history",
            Self::Undo => "Undo removal or playback change",
            Self::Lyrics => "Lyrics",
            Self::Queue => "Queue",
            Self::MiniPlayer => "Mini player",
            Self::FloatingLyrics => "Floating lyrics bar",
            Self::FullScreen => "Full screen",
        }
    }

    pub fn default_bind(self) -> Keybind {
        let plain = |key| Keybind { key, command: false, shift: false, alt: false };
        let cmd = |key| Keybind { key, command: true, shift: false, alt: false };
        let shift = |key| Keybind { key, command: false, shift: true, alt: false };
        let cmd_shift = |key| Keybind { key, command: true, shift: true, alt: false };
        match self {
            Self::PlayPause => plain(BindKey::Space),
            Self::PreviousTrack => cmd(BindKey::Left),
            Self::NextTrack => cmd(BindKey::Right),
            Self::SeekBack => shift(BindKey::Left),
            Self::SeekForward => shift(BindKey::Right),
            Self::Shuffle => cmd(BindKey::Char('s')),
            Self::Repeat => cmd(BindKey::Char('r')),
            Self::VolumeUp => cmd(BindKey::Up),
            Self::VolumeDown => cmd(BindKey::Down),
            Self::Mute => plain(BindKey::Char('m')),
            Self::Search => cmd(BindKey::Char('k')),
            Self::FindInPage => cmd(BindKey::Char('f')),
            Self::JumpToCurrent => cmd(BindKey::Char('j')),
            Self::History => cmd(BindKey::Char('h')),
            Self::Undo => cmd(BindKey::Char('z')),
            Self::Lyrics => plain(BindKey::Char('l')),
            Self::Queue => plain(BindKey::Char('q')),
            Self::MiniPlayer => cmd_shift(BindKey::Char('m')),
            Self::FloatingLyrics => cmd_shift(BindKey::Char('l')),
            Self::FullScreen => plain(BindKey::F11),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BindKey {
    Enter,
    Tab,
    Space,
    Backspace,
    Delete,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    F11,
    Char(char),
}

impl BindKey {
    pub fn from_key(key: Key) -> Option<Self> {
        match key {
            Key::Enter => Some(Self::Enter),
            Key::Escape => None,
            Key::Tab => Some(Self::Tab),
            Key::Space => Some(Self::Space),
            Key::Backspace => Some(Self::Backspace),
            Key::Delete => Some(Self::Delete),
            Key::Left => Some(Self::Left),
            Key::Right => Some(Self::Right),
            Key::Up => Some(Self::Up),
            Key::Down => Some(Self::Down),
            Key::Home => Some(Self::Home),
            Key::End => Some(Self::End),
            Key::PageUp => Some(Self::PageUp),
            Key::PageDown => Some(Self::PageDown),
            Key::F11 => Some(Self::F11),
            Key::Char(c) => Some(Self::Char(c.to_ascii_lowercase())),
        }
    }

    fn label(self) -> String {
        match self {
            Self::Enter => "Enter".into(),
            Self::Tab => "Tab".into(),
            Self::Space => "Space".into(),
            Self::Backspace => "Backspace".into(),
            Self::Delete => "Delete".into(),
            Self::Left => "←".into(),
            Self::Right => "→".into(),
            Self::Up => "↑".into(),
            Self::Down => "↓".into(),
            Self::Home => "Home".into(),
            Self::End => "End".into(),
            Self::PageUp => "PgUp".into(),
            Self::PageDown => "PgDn".into(),
            Self::F11 => "F11".into(),
            Self::Char(c) => c.to_ascii_uppercase().to_string(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Keybind {
    pub key: BindKey,
    #[serde(default)]
    pub command: bool,
    #[serde(default)]
    pub shift: bool,
    #[serde(default)]
    pub alt: bool,
}

impl Keybind {
    pub fn from_input(key: Key, m: Modifiers) -> Option<Self> {
        let key = BindKey::from_key(key)?;
        Some(Self {
            key,
            command: m.command,
            shift: m.shift,
            alt: m.alt,
        })
    }

    pub fn matches(self, key: Key, m: Modifiers) -> bool {
        BindKey::from_key(key) == Some(self.key)
            && m.command == self.command
            && m.shift == self.shift
            && m.alt == self.alt
    }

    pub fn label(self) -> String {
        let mut parts = Vec::new();
        if self.command {
            parts.push(if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" });
        }
        if self.alt {
            parts.push("Alt");
        }
        if self.shift {
            parts.push("Shift");
        }
        let key_s = self.key.label();
        if parts.is_empty() {
            key_s
        } else {
            format!("{}+{}", parts.join("+"), key_s)
        }
    }
}

/// Consumes a matching keybind from `ctx.input.keys` if present.
pub fn take_action(ctx: &mut Context, bind: Option<Keybind>) -> bool {
    let Some(bind) = bind else { return false };
    let keys = &mut ctx.input.keys;
    let before = keys.len();
    keys.retain(|(k, m)| !bind.matches(*k, *m));
    keys.len() != before
}

impl Extras {
    pub fn keybind(&self, action: ShortcutAction) -> Option<Keybind> {
        self.keybinds
            .get(&action)
            .copied()
            .unwrap_or_else(|| Some(action.default_bind()))
    }

    pub fn is_keybind_custom(&self, action: ShortcutAction) -> bool {
        self.keybinds.contains_key(&action)
    }

    pub fn has_custom_keybinds(&self) -> bool {
        !self.keybinds.is_empty()
    }

    pub fn set_keybind(&mut self, action: ShortcutAction, bind: Option<Keybind>) {
        if let Some(kb) = bind {
            // Clear any conflicting shortcut bound to the exact same key combination.
            for other in ShortcutAction::ALL {
                if other != action && self.keybind(other) == Some(kb) {
                    self.keybinds.insert(other, None);
                }
            }
        }
        if bind == Some(action.default_bind()) {
            self.keybinds.remove(&action);
        } else {
            self.keybinds.insert(action, bind);
        }
    }

    pub fn reset_keybind(&mut self, action: ShortcutAction) {
        self.keybinds.remove(&action);
    }

    pub fn reset_keybinds(&mut self) {
        self.keybinds.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keybinds_default_roundtrip_and_conflict_clearing() {
        let mut extra = Extras::default();
        assert_eq!(extra.keybind(ShortcutAction::Lyrics), Some(ShortcutAction::Lyrics.default_bind()));
        let custom = Keybind {
            key: BindKey::Char('y'),
            command: false,
            shift: false,
            alt: false,
        };
        extra.set_keybind(ShortcutAction::Lyrics, Some(custom));
        assert_eq!(extra.keybind(ShortcutAction::Lyrics), Some(custom));
        // Rebinding Queue to the same key unbinds Lyrics cleanly.
        extra.set_keybind(ShortcutAction::Queue, Some(custom));
        assert_eq!(extra.keybind(ShortcutAction::Queue), Some(custom));
        assert_eq!(extra.keybind(ShortcutAction::Lyrics), None);
        let json = serde_json::to_string(&extra.keybinds).unwrap();
        let back: std::collections::HashMap<ShortcutAction, Option<Keybind>> =
            serde_json::from_str(&json).unwrap();
        assert_eq!(back.get(&ShortcutAction::Queue).copied().flatten(), Some(custom));
        assert_eq!(back.get(&ShortcutAction::Lyrics).copied(), Some(None));
        extra.reset_keybinds();
        assert!(!extra.has_custom_keybinds());
        assert_eq!(extra.keybind(ShortcutAction::Lyrics), Some(ShortcutAction::Lyrics.default_bind()));
    }
}
