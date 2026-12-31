//! `settings.ini` of a TeamSpeak 3 sound pack. Each line names an event and
//! what to do: `YOU_WERE_BANNED = play("you_were_banned.wav")`. Quotes are
//! optional. `say(...)` reads a text aloud, which Sideband can't do.

use std::collections::HashMap;

use super::About;
use crate::voice::Cue;

/// TeamSpeak's events for each sound here, the best match first.
const EVENTS: [(Cue, &[&str]); 13] = [
    (Cue::DirectMessage, &["CHAT_RECEIVED_MESSAGE_CLIENT"]),
    (Cue::Mention, &["CHAT_RECEIVED_MESSAGE_CHANNEL"]),
    (Cue::ChannelMessage, &["CHAT_RECEIVED_MESSAGE_CHANNEL"]),
    (
        Cue::Join,
        &[
            "CLIENT_SWITCHED_TO_CURRENT_CHANNEL_STAYS",
            "CLIENT_SWITCHED_TO_CURRENT_CHANNEL_APPEARS",
            "CLIENT_CONNECTION_CONNECTED_CURRENT_CHANNEL",
        ],
    ),
    (
        Cue::Leave,
        &[
            "CLIENT_SWITCHED_FROM_CURRENT_CHANNEL_STAYS",
            "CLIENT_SWITCHED_FROM_CURRENT_CHANNEL_DISAPPEARS",
            "CLIENT_CONNECTION_DISCONNECTED_CURRENT_CHANNEL",
        ],
    ),
    (Cue::Mute, &["SOUND_CAPTURE_MUTED"]),
    (Cue::Unmute, &["SOUND_CAPTURE_UNMUTED"]),
    (Cue::Deafen, &["SOUND_PLAYBACK_MUTED"]),
    (Cue::Moved, &["YOU_WERE_MOVED_TO_DIFFERENT_CHANNEL"]),
    (Cue::Lost, &["CONNECTION_LOST_CONNECTION"]),
    (Cue::Restored, &["CONNECTION_CONNECTED"]),
    (Cue::Kicked, &["YOU_WERE_KICKED_FROM_SERVER"]),
    (Cue::Banned, &["YOU_WERE_BANNED"]),
];

/// The files to try for each sound, the best match first.
pub(super) type Sources = Vec<(Cue, Vec<String>)>;

/// The pack's name and author, and the files to try for each sound. `None`
/// when this isn't a sound pack: other TeamSpeak files have the same name.
pub(super) fn read(text: &str) -> Option<(About, Sources)> {
    let mut section = "";
    let (mut info, mut events) = (HashMap::new(), HashMap::new());
    let mut found = false;
    for line in text.trim_start_matches('\u{feff}').lines().map(str::trim) {
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = name;
            found |= name.eq_ignore_ascii_case("soundfiles");
        } else if !line.starts_with(['#', ';'])
            && let Some((key, value)) = line.split_once('=')
        {
            let (key, value) = (key.trim().to_uppercase(), value.trim());
            if section.eq_ignore_ascii_case("info") {
                info.insert(key, value.trim_matches('"').to_owned());
            } else if let Some(file) = played(value) {
                events.insert(key, file);
            }
        }
    }
    if !found {
        return None;
    }
    let sources = EVENTS
        .iter()
        .map(|(cue, keys)| {
            let files = keys.iter().filter_map(|key| events.get(*key).cloned());
            (*cue, files.collect())
        })
        .collect();
    let about = About {
        name: info
            .remove("NAME")
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "TeamSpeak sound pack".into()),
        author: info.remove("AUTHOR").unwrap_or_default(),
    };
    Some((about, sources))
}

/// The file in `play(...)`.
fn played(value: &str) -> Option<String> {
    let start = value.to_ascii_lowercase().find("play(")? + "play(".len();
    let file = value[start..].split_once(')')?.0;
    let file = file.trim().trim_matches(['"', '\'']).trim();
    // The sound depends on who it is about. Neutral is neither a friend nor
    // someone blocked.
    let file = file
        .replace("${clientType}", "neutral")
        .replace("${clienttype}", "neutral");
    (!file.is_empty()).then_some(file)
}
