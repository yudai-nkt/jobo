//! The language's own names (Rule 10.14): built-in types, the constants
//! of the prelude (Rules 7.3, 7.17) and the vocabulary of chapters 3-8.

/// `HostKey`'s values, in usage order (ch. 11, appendix: host key names).
pub(crate) static HOST_KEYS: &[&str] = &[
    "A",
    "B",
    "C",
    "D",
    "E",
    "F",
    "G",
    "H",
    "I",
    "J",
    "K",
    "L",
    "M",
    "N",
    "O",
    "P",
    "Q",
    "R",
    "S",
    "T",
    "U",
    "V",
    "W",
    "X",
    "Y",
    "Z",
    "N1",
    "N2",
    "N3",
    "N4",
    "N5",
    "N6",
    "N7",
    "N8",
    "N9",
    "N0",
    "Enter",
    "Escape",
    "Backspace",
    "Tab",
    "Space",
    "Minus",
    "Equal",
    "LeftBracket",
    "RightBracket",
    "Backslash",
    "NonUsHash",
    "Semicolon",
    "Quote",
    "Grave",
    "Comma",
    "Period",
    "Slash",
    "CapsLock",
    "F1",
    "F2",
    "F3",
    "F4",
    "F5",
    "F6",
    "F7",
    "F8",
    "F9",
    "F10",
    "F11",
    "F12",
    "PrintScreen",
    "ScrollLock",
    "Pause",
    "Insert",
    "Home",
    "PageUp",
    "Delete",
    "End",
    "PageDown",
    "Right",
    "Left",
    "Down",
    "Up",
    "NumLock",
    "KeypadSlash",
    "KeypadAsterisk",
    "KeypadMinus",
    "KeypadPlus",
    "KeypadEnter",
    "Keypad1",
    "Keypad2",
    "Keypad3",
    "Keypad4",
    "Keypad5",
    "Keypad6",
    "Keypad7",
    "Keypad8",
    "Keypad9",
    "Keypad0",
    "KeypadPeriod",
    "NonUsBackslash",
    "Application",
    "Power",
    "KeypadEqual",
    "F13",
    "F14",
    "F15",
    "F16",
    "F17",
    "F18",
    "F19",
    "F20",
    "F21",
    "F22",
    "F23",
    "F24",
    "Execute",
    "Help",
    "Menu",
    "Select",
    "KeyboardStop",
    "Again",
    "Undo",
    "Cut",
    "Copy",
    "Paste",
    "Find",
    "KeyboardMute",
    "KeyboardVolumeUp",
    "KeyboardVolumeDown",
    "LockingCapsLock",
    "LockingNumLock",
    "LockingScrollLock",
    "KeypadComma",
    "KeypadEqualSign",
    "International1",
    "International2",
    "International3",
    "International4",
    "International5",
    "International6",
    "International7",
    "International8",
    "International9",
    "Lang1",
    "Lang2",
    "Lang3",
    "Lang4",
    "Lang5",
    "Lang6",
    "Lang7",
    "Lang8",
    "Lang9",
    "AlternateErase",
    "SysReq",
    "Cancel",
    "Clear",
    "Prior",
    "Return",
    "Separator",
    "Out",
    "Oper",
    "ClearAgain",
    "CrSel",
    "ExSel",
    "Keypad00",
    "Keypad000",
    "ThousandsSeparator",
    "DecimalSeparator",
    "CurrencyUnit",
    "CurrencySubunit",
    "KeypadLeftParen",
    "KeypadRightParen",
    "KeypadLeftBrace",
    "KeypadRightBrace",
    "KeypadTab",
    "KeypadBackspace",
    "KeypadA",
    "KeypadB",
    "KeypadC",
    "KeypadD",
    "KeypadE",
    "KeypadF",
    "KeypadXor",
    "KeypadCaret",
    "KeypadPercent",
    "KeypadLess",
    "KeypadGreater",
    "KeypadAmpersand",
    "KeypadDoubleAmpersand",
    "KeypadBar",
    "KeypadDoubleBar",
    "KeypadColon",
    "KeypadHash",
    "KeypadSpace",
    "KeypadAt",
    "KeypadExclamation",
    "KeypadMemoryStore",
    "KeypadMemoryRecall",
    "KeypadMemoryClear",
    "KeypadMemoryAdd",
    "KeypadMemorySubtract",
    "KeypadMemoryMultiply",
    "KeypadMemoryDivide",
    "KeypadPlusMinus",
    "KeypadClear",
    "KeypadClearEntry",
    "KeypadBinary",
    "KeypadOctal",
    "KeypadDecimal",
    "KeypadHexadecimal",
];

/// `Modifier`'s values (Rule 7.3).
pub(crate) static MODIFIERS: &[&str] = &[
    "LCtrl", "LShift", "LAlt", "LGui", "RCtrl", "RShift", "RAlt", "RGui",
];

/// `ConsumerControl`'s values, in the order of Rule 7.3's table.
pub(crate) static CONSUMER_CONTROLS: &[&str] = &[
    "VolumeUp",
    "VolumeDown",
    "Mute",
    "PlayPause",
    "NextTrack",
    "PrevTrack",
    "Stop",
    "Eject",
    "FastForward",
    "Rewind",
    "BrightnessUp",
    "BrightnessDown",
    "Calculator",
    "Mail",
    "MyComputer",
    "MediaSelect",
    "WwwSearch",
    "WwwHome",
    "WwwBack",
    "WwwForward",
    "WwwStop",
    "WwwRefresh",
    "WwwFavorites",
];

/// `HostLed`'s values (Rule 7.3).
pub(crate) static HOST_LEDS: &[&str] = &["Num", "Caps", "Scroll", "Compose", "Kana"];

/// The built-in types (Rule 10.14); they cannot be shadowed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum BuiltinType {
    Int,
    Bool,
    Duration,
    Set,
    Option,
    Behavior,
    Output,
    KeyIntent,
    HostKey,
    Modifier,
    ConsumerControl,
    HostLed,
    Firmware,
    PhysicalKey,
    InputSource,
    Half,
}

const TYPES: [(&str, BuiltinType); 16] = [
    ("Int", BuiltinType::Int),
    ("Bool", BuiltinType::Bool),
    ("Duration", BuiltinType::Duration),
    ("Set", BuiltinType::Set),
    ("Option", BuiltinType::Option),
    ("Behavior", BuiltinType::Behavior),
    ("Output", BuiltinType::Output),
    ("KeyIntent", BuiltinType::KeyIntent),
    ("HostKey", BuiltinType::HostKey),
    ("Modifier", BuiltinType::Modifier),
    ("ConsumerControl", BuiltinType::ConsumerControl),
    ("HostLed", BuiltinType::HostLed),
    ("Firmware", BuiltinType::Firmware),
    ("PhysicalKey", BuiltinType::PhysicalKey),
    ("InputSource", BuiltinType::InputSource),
    ("Half", BuiltinType::Half),
];

pub(crate) fn builtin_type(name: &str) -> Option<BuiltinType> {
    TYPES.iter().find(|(n, _)| *n == name).map(|&(_, t)| t)
}

/// A constant of the prelude (Rules 7.3, 7.17): the index into its table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Constant {
    HostKey(u16),
    Modifier(u8),
    Consumer(u8),
    HostLed(u8),
}

/// The prelude constant named `name`, if any. Host keys, modifiers,
/// consumer controls and host LEDs have distinct names, except that
/// none of them collides: `Mute` and `Stop` are consumer controls
/// (the host keys are `KeyboardMute`, `KeyboardStop`).
pub(crate) fn constant(name: &str) -> Option<Constant> {
    fn index(table: &[&str], name: &str) -> Option<usize> {
        table.iter().position(|n| *n == name)
    }
    if let Some(i) = index(HOST_KEYS, name) {
        return Some(Constant::HostKey(i as u16));
    }
    if let Some(i) = index(MODIFIERS, name) {
        return Some(Constant::Modifier(i as u8));
    }
    if let Some(i) = index(CONSUMER_CONTROLS, name) {
        return Some(Constant::Consumer(i as u8));
    }
    index(HOST_LEDS, name).map(|i| Constant::HostLed(i as u8))
}

/// `Int.MIN`, `Int.MAX` and `Duration.MAX` (Rules 7.8, 7.9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Limit {
    IntMin,
    IntMax,
    DurationMax,
}

pub(crate) fn limit(ty: BuiltinType, name: &str) -> Option<Limit> {
    match (ty, name) {
        (BuiltinType::Int, "MIN") => Some(Limit::IntMin),
        (BuiltinType::Int, "MAX") => Some(Limit::IntMax),
        (BuiltinType::Duration, "MAX") => Some(Limit::DurationMax),
        _ => None,
    }
}

/// The constant named `name` among the values of one built-in type, for
/// qualified names such as `HostKey.Comma` (Rule 7.17).
pub(crate) fn constant_of(ty: BuiltinType, name: &str) -> Option<Constant> {
    let table = match ty {
        BuiltinType::HostKey => HOST_KEYS,
        BuiltinType::Modifier => MODIFIERS,
        BuiltinType::ConsumerControl => CONSUMER_CONTROLS,
        BuiltinType::HostLed => HOST_LEDS,
        _ => return None,
    };
    let i = table.iter().position(|n| *n == name)?;
    Some(match ty {
        BuiltinType::HostKey => Constant::HostKey(i as u16),
        BuiltinType::Modifier => Constant::Modifier(i as u8),
        BuiltinType::ConsumerControl => Constant::Consumer(i as u8),
        _ => Constant::HostLed(i as u8),
    })
}

/// The vocabulary of chapters 3–8 used in expressions (Rule 10.14); it
/// cannot be shadowed. Hardware part values (`direct`, `led`, …) are
/// checked with ch. 4 (plan 3c), not here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Vocab {
    /// `bootloader(…)` (Rule 6.9).
    Bootloader,
    /// `reset()` (Rule 6.9).
    Reset,
    /// `half(k)` (Rule 7.4).
    Half,
    /// `host`, the host state (Rule 4.24).
    Host,
    /// `intent(k, add:, suppress:)` (Rule 3.12).
    Intent,
    /// `size(s)` (Rule 7.11).
    Size,
    /// `Some` and `None` of `Option` (Rule 7.11).
    Some,
    None,
    /// `Kb` and `Consumer` of `Output` (Rule 7.3).
    Kb,
    Consumer,
    /// `Key(k)` of `InputSource` (Rule 7.4).
    Key,
}

const VOCAB: [(&str, Vocab); 11] = [
    ("bootloader", Vocab::Bootloader),
    ("reset", Vocab::Reset),
    ("half", Vocab::Half),
    ("host", Vocab::Host),
    ("intent", Vocab::Intent),
    ("size", Vocab::Size),
    ("Some", Vocab::Some),
    ("None", Vocab::None),
    ("Kb", Vocab::Kb),
    ("Consumer", Vocab::Consumer),
    ("Key", Vocab::Key),
];

pub(crate) fn vocab(name: &str) -> Option<Vocab> {
    VOCAB.iter().find(|(n, _)| *n == name).map(|&(_, v)| v)
}

/// The fields of `host` (Rule 4.24), all `Bool`.
pub(crate) const HOST_FIELDS: [&str; 6] = [
    "num_lock",
    "caps_lock",
    "scroll_lock",
    "compose",
    "kana",
    "suspended",
];

#[cfg(test)]
#[allow(clippy::disallowed_macros, clippy::disallowed_methods)]
mod tests {
    use super::*;

    /// The host key names of ch. 11's appendix, ranges expanded, in
    /// usage order.
    fn appendix_names() -> Vec<String> {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../docs/spec/11-concrete-syntax.md"
        );
        let text = std::fs::read_to_string(path).unwrap();
        let start = text.find("## Appendix: host key names").unwrap();
        let end = start + text[start..].find("\nThe modifiers are").unwrap();
        let mut names: Vec<(u32, String)> = Vec::new();
        for line in text[start..end]
            .lines()
            .filter(|l| l.starts_with('|') && l.contains("0x"))
        {
            let cells: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
            for pair in [
                (cells[0], cells[1]),
                (
                    cells.get(3).copied().unwrap_or(""),
                    cells.get(4).copied().unwrap_or(""),
                ),
            ] {
                if pair.0.is_empty() {
                    continue;
                }
                let usages: Vec<u32> = pair
                    .0
                    .split('–')
                    .map(|u| u32::from_str_radix(u.trim_start_matches("0x"), 16).unwrap())
                    .collect();
                let ends: Vec<&str> = pair.1.split('–').map(|n| n.trim_matches('`')).collect();
                if usages.len() == 1 {
                    names.push((usages[0], ends[0].to_string()));
                    continue;
                }
                let (first, last) = (ends[0], ends[1]);
                let digits = first.trim_start_matches(|c: char| !c.is_ascii_digit());
                let expanded: Vec<String> = if first == "A" {
                    ('A'..='Z').map(String::from).collect()
                } else if !digits.is_empty() && digits.len() < first.len()
                    || first.chars().all(|c| c.is_ascii_digit())
                {
                    let prefix = &first[..first.len() - digits.len()];
                    let to: u32 = last[prefix.len()..].parse().unwrap();
                    (digits.parse::<u32>().unwrap()..=to)
                        .map(|i| format!("{prefix}{i}"))
                        .collect()
                } else {
                    let prefix = &first[..first.len() - 1];
                    let (a, b) = (first.chars().last().unwrap(), last.chars().last().unwrap());
                    (a..=b).map(|c| format!("{prefix}{c}")).collect()
                };
                assert_eq!(expanded.len() as u32, usages[1] - usages[0] + 1, "{line}");
                for (i, n) in expanded.into_iter().enumerate() {
                    names.push((usages[0] + i as u32, n));
                }
            }
        }
        names.sort();
        names.into_iter().map(|(_, n)| n).collect()
    }

    #[test]
    fn host_keys_are_the_appendixs() {
        assert_eq!(HOST_KEYS, appendix_names());
    }

    #[test]
    fn consumer_controls_are_rule_7_3s() {
        assert_eq!(CONSUMER_CONTROLS.len(), 23);
        assert!(CONSUMER_CONTROLS.contains(&"WwwFavorites"));
    }

    #[test]
    fn prelude_names_are_distinct() {
        let all: Vec<&str> = [HOST_KEYS, MODIFIERS, CONSUMER_CONTROLS, HOST_LEDS].concat();
        let mut sorted = all.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), all.len());
    }

    #[test]
    fn lookups() {
        assert_eq!(constant("A"), Some(Constant::HostKey(0)));
        assert_eq!(constant("LShift"), Some(Constant::Modifier(1)));
        assert_eq!(constant("Mute"), Some(Constant::Consumer(2)));
        assert_eq!(constant("Caps"), Some(Constant::HostLed(1)));
        assert_eq!(constant("Nope"), None);
        assert_eq!(
            constant_of(BuiltinType::HostKey, "Comma"),
            constant("Comma")
        );
        assert_eq!(constant_of(BuiltinType::Modifier, "A"), None);
        assert_eq!(builtin_type("Behavior"), Some(BuiltinType::Behavior));
        assert_eq!(vocab("bootloader"), Some(Vocab::Bootloader));
    }
}
