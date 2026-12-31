use super::*;

/// A tone, as 16-bit stereo at `rate`.
fn wav(rate: u32, millis: u32, volume: f32) -> Vec<u8> {
    let frames = rate * millis / 1000;
    let mut file = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x02\0".to_vec();
    file.extend(rate.to_le_bytes());
    file.extend((rate * 4).to_le_bytes());
    file.extend([4, 0, 16, 0]);
    // A part to skip, of an odd length.
    file.extend(b"LIST\x03\0\0\0abc\0data");
    file.extend((frames * 4).to_le_bytes());
    for index in 0..frames {
        #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
        let sample = {
            let time = index as f32 / rate as f32;
            ((time * 440.0 * std::f32::consts::TAU).sin() * volume * 32767.0) as i16
        };
        file.extend(sample.to_le_bytes());
        file.extend(sample.to_le_bytes());
    }
    file
}

fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in files {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn cues(pack: &PackFile) -> Vec<Cue> {
    pack.sounds.iter().map(|(cue, _)| cue).collect()
}

fn loudness(clip: &Clip) -> f32 {
    let samples: Vec<f32> = clip.frames().flatten().step_by(2).collect();
    #[allow(clippy::cast_precision_loss)]
    let power = |w: &[f32]| (w.iter().map(|s| s * s).sum::<f32>() / w.len() as f32).sqrt();
    samples
        .windows(2400)
        .step_by(240)
        .map(power)
        .fold(0.0, f32::max)
}

#[test]
fn a_sideband_pack_replaces_only_its_own_sounds() {
    let file = zip(&[
        (
            "Radio/pack.json",
            br#"{"name":" Radio \u202e","author":"Mina"}"#,
        ),
        ("Radio/Join.wav", &wav(48_000, 300, 1.0)),
        ("Radio/direct-message.wav", &wav(44_100, 200, 0.5)),
        ("Radio/leave.wav", b"not a sound"),
        ("Radio/notes.txt", b"hello"),
        ("__MACOSX/Radio/pack.json", b"\0"),
    ]);
    let pack = read(&file).unwrap();
    assert_eq!(
        (pack.name.as_str(), pack.author.as_str()),
        ("Radio", "Mina")
    );
    assert_eq!(cues(&pack), [Cue::Join, Cue::DirectMessage]);
    assert_eq!(pack.sounds.clip(Cue::Join).duration().as_millis(), 300);
    assert_eq!(pack.sounds.clip(Cue::Leave).pcm(), Cue::Leave.clip().pcm());
}

#[test]
fn the_example_pack_has_every_sound() {
    let file = include_bytes!("../../../../examples/sound-packs/radio-operator.sideband-sounds");
    let pack = read(file).unwrap();
    assert_eq!(pack.name, "Radio Operator");
    assert_eq!(cues(&pack).len(), Cue::ALL.len());
}

#[test]
fn a_mark_from_a_windows_editor_is_fine() {
    let file = zip(&[
        ("pack.json", b"\xef\xbb\xbf{\"name\":\"Radio\"}"),
        ("join.wav", &wav(48_000, 20, 0.5)),
    ]);
    assert_eq!(read(&file).unwrap().name, "Radio");
}

#[test]
fn sounds_are_as_loud_as_wood_whatever_the_file_says() {
    for (rate, volume) in [(8_000, 1.0), (22_050, 0.02), (48_000, 1.0), (96_000, 0.3)] {
        let clip = wav::read(&wav(rate, 400, volume)).unwrap();
        let loud = loudness(&clip);
        assert!((0.028..0.042).contains(&loud), "{rate} {volume}: {loud}");
        let millis = clip.duration().as_millis();
        assert!((400..=420).contains(&millis), "{rate}: {millis} ms");
        let samples: Vec<_> = clip.frames().flatten().collect();
        assert!(samples[0].abs() < 0.001 && samples.last().unwrap().abs() < 0.001);
    }
    let silent = wav::read(&wav(48_000, 100, 0.0)).unwrap();
    assert!(silent.pcm().iter().all(|byte| *byte == 0));
}

#[test]
fn long_sounds_stop_after_five_seconds() {
    let clip = wav::read(&wav(48_000, 9_000, 0.5)).unwrap();
    assert_eq!(clip.duration().as_secs(), 5);
}

#[test]
fn sample_formats_agree() {
    let make = |kind: u16, bits: u16, sample: &dyn Fn(f64) -> Vec<u8>| {
        let mut file = b"RIFF\0\0\0\0WAVEfmt ".to_vec();
        file.extend([16, 0, 0, 0]);
        file.extend(kind.to_le_bytes());
        file.extend([1, 0, 0x80, 0xbb, 0, 0, 0, 0, 0, 0, 0, 0]);
        file.extend(bits.to_le_bytes());
        file.extend(b"data\xff\xff\xff\xff");
        for index in 0..4800 {
            file.extend(sample((f64::from(index) * 0.05).sin() * 0.5));
        }
        wav::read(&file).unwrap()
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let clips = [
        make(1, 8, &|s| vec![(s * 128.0 + 128.0) as u8]),
        make(1, 16, &|s| ((s * 32768.0) as i16).to_le_bytes().to_vec()),
        make(1, 24, &|s| {
            ((s * 8_388_608.0) as i32).to_le_bytes()[..3].to_vec()
        }),
        make(1, 32, &|s| {
            ((s * 2_147_483_648.0) as i32).to_le_bytes().to_vec()
        }),
        make(3, 32, &|s| (s as f32).to_le_bytes().to_vec()),
        make(3, 64, &|s| s.to_le_bytes().to_vec()),
    ];
    let exact: Vec<_> = clips[5].frames().flatten().collect();
    for clip in &clips {
        let samples = clip.frames().flatten();
        assert!(samples.zip(&exact).all(|(a, b)| (a - b).abs() < 0.001));
    }
}

const TEAMSPEAK: &str = r#"
[info]
name = Lobby
author = "Owen"
[soundfiles]
# CONNECTION_LOST_CONNECTION = play("banned.wav")
CONNECTION_LOST_CONNECTION = say("Connection lost")
CLIENT_SWITCHED_TO_CURRENT_CHANNEL_STAYS =
CLIENT_SWITCHED_TO_CURRENT_CHANNEL_APPEARS = play(${clientType}_in.wav)
YOU_WERE_BANNED = play("BANNED.wav")
SOUND_CAPTURE_MUTED = play("..\shared\mute.wav")
SOUND_CAPTURE_UNMUTED = play("../default/unmute.wav")
YOU_WERE_KICKED_FROM_SERVER = play("../../../../etc/kicked.wav")
"#;

#[test]
fn a_teamspeak_pack_plays_what_fits() {
    let sound = wav(22_050, 100, 0.5);
    let file = zip(&[
        ("package.ini", b"Name = Lobby"),
        ("sound/lobby/settings.ini", TEAMSPEAK.as_bytes()),
        ("sound/lobby/neutral_in.wav", &sound),
        ("sound/lobby/banned.wav", &sound),
        ("sound\\shared\\mute.wav", &sound),
        ("etc/kicked.wav", &sound),
    ]);
    let pack = read(&file).unwrap();
    assert_eq!(
        (pack.name.as_str(), pack.author.as_str()),
        ("Lobby", "Owen")
    );
    assert_eq!(cues(&pack), [Cue::Join, Cue::Mute, Cue::Banned]);
}

/// Many packs fill events they have no sound for with a click.
#[test]
fn placeholders_in_a_teamspeak_pack_play_wood() {
    let settings = br#"[soundfiles]
CHAT_RECEIVED_MESSAGE_CLIENT = play("click.wav")
SOUND_CAPTURE_MUTED = play("silent.wav")
SOUND_CAPTURE_UNMUTED = play("short.wav")
CLIENT_SWITCHED_TO_CURRENT_CHANNEL_STAYS = play("click.wav")
CLIENT_SWITCHED_TO_CURRENT_CHANNEL_APPEARS = play("in.wav")"#;
    let sounds = [
        ("click.wav", wav(48_000, 6, 0.5)),
        ("silent.wav", wav(48_000, 400, 0.0)),
        ("short.wav", wav(48_000, 50, 0.5)),
        ("in.wav", wav(48_000, 300, 0.5)),
    ];
    let mut files = vec![("settings.ini", &settings[..])];
    files.extend(sounds.iter().map(|(name, bytes)| (*name, &bytes[..])));
    let pack = read(&zip(&files)).unwrap();
    assert_eq!(cues(&pack), [Cue::Join, Cue::Unmute]);
    assert_eq!(pack.sounds.clip(Cue::Join).duration().as_millis(), 300);
}

#[test]
fn other_files_are_refused() {
    let problem = |file: &[u8]| read(file).unwrap_err();
    assert_eq!(problem(b"hello"), Problem::NotAPack);
    assert_eq!(problem(&zip(&[("a.txt", b"")])), Problem::NotAPack);
    let other = zip(&[("settings.ini", b"[info]\nname=Skin")]);
    assert_eq!(problem(&other), Problem::NotAPack);
    let unnamed = zip(&[("pack.json", br#"{"name":"  "}"#)]);
    assert_eq!(problem(&unnamed), Problem::BadAbout);
    let broken = zip(&[("pack.json", b"{name: Radio}")]);
    assert_eq!(problem(&broken), Problem::BadAbout);
    let empty = zip(&[("pack.json", br#"{"name":"Empty"}"#)]);
    assert_eq!(problem(&empty), Problem::NoSounds);
}

#[test]
fn a_sound_that_unpacks_too_large_is_left_out() {
    let mut huge = wav(48_000, 100, 0.5);
    huge.resize(usize::try_from(MAX_SOUND).unwrap() + 1, 0);
    let file = zip(&[
        ("pack.json", br#"{"name":"Big"}"#),
        ("join.wav", &huge),
        ("leave.wav", &wav(48_000, 100, 0.5)),
    ]);
    assert_eq!(cues(&read(&file).unwrap()), [Cue::Leave]);
}

#[test]
fn damaged_files_never_panic() {
    let file = zip(&[
        ("pack.json", br#"{"name":"Cut"}"#),
        ("join.wav", &wav(48_000, 2, 0.5)),
    ]);
    for end in 0..file.len() {
        let _ = read(&file[..end]);
        let mut changed = file.clone();
        changed[end] ^= 0xff;
        let _ = read(&changed);
    }
    let sound = wav(48_000, 2, 0.5);
    for end in 0..sound.len() {
        let _ = wav::read(&sound[..end]);
    }
}

/// Two seconds, silent but for a tone from 1.0 to 1.5.
const TONES: [(&str, &[u8]); 5] = [
    ("tone.mp3", include_bytes!("samples/tone.mp3")),
    ("tone.m4a", include_bytes!("samples/tone.m4a")),
    ("tone.ogg", include_bytes!("samples/tone.ogg")),
    ("opus.ogg", include_bytes!("samples/tone-opus.ogg")),
    ("tone.flac", include_bytes!("samples/tone.flac")),
];

fn open(name: &str, file: &'static [u8]) -> Result<AudioFile, Unreadable> {
    AudioFile::open(Cursor::new(file), file.len() as u64, name)
}

fn loudest(clip: &Clip) -> i16 {
    let samples = clip.pcm().as_chunks().0.iter();
    samples.map(|s| i16::from_le_bytes(*s)).max().unwrap()
}

#[test]
fn every_kind_of_audio_file_can_be_drawn_and_cut() {
    for (name, file) in TONES {
        let audio = open(name, file).unwrap();
        assert!((audio.length().unwrap() - 2.0).abs() < 0.1, "{name}");
        let mut peaks: Vec<u8> = Vec::new();
        let length = audio.peaks(|more| peaks.extend(more)).unwrap();
        assert!((length - 2.0).abs() < 0.1, "{name}: {length}");
        assert!((195..=210).contains(&peaks.len()), "{name}");
        assert!(peaks[10..90].iter().all(|peak| *peak < 5), "{name}");
        assert!(peaks[110..140].iter().all(|peak| *peak > 50), "{name}");

        let tone = open(name, file).unwrap().part(1.1, 1.4).unwrap();
        let millis = tone.duration().as_millis();
        assert!((290..=320).contains(&millis), "{name}: {millis}");
        assert!(loudest(&tone) > 1000, "{name}");
        // The cut starts where it should, whatever the file's own steps.
        let around = open(name, file).unwrap().part(0.9, 1.6).unwrap();
        let silent = around.pcm().as_chunks::<2>().0[480..3800].iter();
        let silent = silent.map(|s| i16::from_le_bytes(*s).unsigned_abs()).max();
        assert!(silent.unwrap() < 200, "{name}: {silent:?}");
    }
}

#[test]
fn a_part_is_five_seconds_at_most_and_other_files_are_refused() {
    let nine_seconds = Clip::from_pcm(&vec![7; 9 * 96_000]);
    let long: &'static [u8] = Box::leak(super::wav::write(&nine_seconds).into_boxed_slice());
    let part = open("long.wav", long).unwrap().part(1.0, 9.0).unwrap();
    assert!((5000..=5020).contains(&part.duration().as_millis()));
    let after = open("long.wav", long).unwrap().part(20.0, 21.0);
    assert_eq!(after.unwrap_err(), Unreadable::Empty);
    for file in [b"".as_slice(), b"MZ not audio", &[0; 5000]] {
        let result = open("song.mp3", file).and_then(|audio| audio.peaks(|_| ()));
        assert_eq!(result.unwrap_err(), Unreadable::Format);
    }
    // One that was cut off plays as far as it goes.
    let half = open("tone.mp3", &TONES[0].1[..TONES[0].1.len() / 2]).unwrap();
    assert!((0.8..1.2).contains(&half.peaks(|_| ()).unwrap()));
}

#[test]
fn a_pack_that_was_made_here_installs_elsewhere() {
    let sounds = [Cue::Join, Cue::Banned].map(|cue| (cue, cue.clip()));
    let made = PackFile {
        name: "Radio".into(),
        author: "Mina".into(),
        sounds: sounds.into_iter().collect(),
    };
    let pack = read(&write(&made).unwrap()).unwrap();
    assert_eq!((&*pack.name, &*pack.author), ("Radio", "Mina"));
    assert_eq!(cues(&pack), [Cue::Join, Cue::Banned]);
    assert_eq!(
        pack.sounds.clip(Cue::Join).duration(),
        Cue::Join.clip().duration()
    );
}
