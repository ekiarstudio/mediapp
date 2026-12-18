//! Kinds, a file's own format, and the cards (S010-R10, R16 to R18, R20).
//!
//! Pure functions over what `media.probe` gave (`MediaInfo`) and the
//! file's path, tested with tables.

use std::path::Path;

use mediapp_engine::workflow::UnavailableCode;
use mediapp_ffmpeg::{FORMATS, InputKind, MediaInfo, StreamInfo};
use serde::Serialize;

use super::actions::{ACTIONS, JOINS, SPEEDS_AND_CROPS, joins};

/// What a waiting file is, from its content (S010-R10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Image,
    Animation,
    Video,
    Audio,
}

impl Kind {
    /// The same kind in spec 005's conversion table (S005-R5).
    fn as_input(self) -> InputKind {
        match self {
            Kind::Image => InputKind::Image,
            Kind::Animation => InputKind::Animation,
            Kind::Video => InputKind::Video,
            Kind::Audio => InputKind::Audio,
        }
    }
}

/// The picture streams: the video streams that are not attached covers.
fn pictures(info: &MediaInfo) -> impl Iterator<Item = &StreamInfo> {
    info.streams
        .iter()
        .filter(|stream| stream.kind == "video" && !stream.attached_picture)
}

/// The kind of a file read (R10, as amended): an image when its one
/// picture has one frame and it has no sound; an animation when it is a
/// GIF or WebP whose one picture has several frames; a video for any other
/// picture, a one-frame picture with sound included; audio for sound with
/// no picture; otherwise none: not usable.
pub fn kind(info: &MediaInfo) -> Option<Kind> {
    let pictures: Vec<&StreamInfo> = pictures(info).collect();
    let sound = info.streams.iter().any(|stream| stream.kind == "audio");
    match pictures.as_slice() {
        [] if sound => Some(Kind::Audio),
        [] => None,
        [one] if !one.several_frames && !sound => Some(Kind::Image),
        [one]
            if one.several_frames
                && matches!(info.container.as_str(), "gif" | "webp_anim" | "webp_pipe") =>
        {
            Some(Kind::Animation)
        }
        _ => Some(Kind::Video),
    }
}

/// True when FFmpeg reads the file with an image reader.
fn image_reader(container: &str) -> bool {
    container == "image2" || container.ends_with("_pipe")
}

/// True when the file is already in the format: its extension is the
/// format's own and its content is of the format's family (R17). FFmpeg
/// cannot tell MP4 from MOV or MKV from WebM by its container, and `.m4a`,
/// `.m4v`, `.3gp` or `.mka` are not MP4 or MKV files by name.
pub fn already_in(info: &MediaInfo, path: &Path, format: &str) -> bool {
    let extension = path
        .extension()
        .map(|extension| extension.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let own_extension = match format {
        "jpg" => matches!(extension.as_str(), "jpg" | "jpeg"),
        _ => extension == format,
    };
    if !own_extension {
        return false;
    }
    let container = info.container.as_str();
    let codec = pictures(info)
        .next()
        .map(|stream| stream.codec.as_str())
        .unwrap_or("");
    let read_as_image = image_reader(container);
    match format {
        "mp4" | "mov" => container == "mov,mp4,m4a,3gp,3g2,mj2",
        "webm" | "mkv" => container == "matroska,webm",
        "gif" => container == "gif" || (read_as_image && codec == "gif"),
        "png" => container == "apng" || (read_as_image && matches!(codec, "png" | "apng")),
        "jpg" => read_as_image && codec == "mjpeg",
        "webp" => matches!(container, "webp" | "webp_anim") || (read_as_image && codec == "webp"),
        _ => false,
    }
}

/// The formats a "Convert to" card of a file read applies to, in the order
/// of `FORMATS`: those its kind allows by S005-R5's table, that it is not
/// already in (R17), and that spec 005's own rule allows too, so that no
/// card ever offers a conversion the engine would refuse (R16).
pub fn formats_for(info: &MediaInfo, path: &Path, kind: Kind) -> Vec<&'static str> {
    let Some(engine_kind) = info.kind() else {
        return Vec::new();
    };
    FORMATS
        .iter()
        .copied()
        .filter(|format| mediapp_ffmpeg::allowed(kind.as_input(), format))
        .filter(|format| !already_in(info, path, format))
        .filter(|format| mediapp_ffmpeg::allowed(engine_kind, format))
        .collect()
}

/// Every action a file read fits: its conversions, then, for a moving
/// picture that is a video, speed, crop and, with sound, mute (S014-R1,
/// S015-R1, S016-R1), and for an image the joins (S017-R1). Sound with a
/// one-picture cover is a video to convert (R10) but not one to edit.
pub fn actions_for(info: &MediaInfo, path: &Path, kind: Kind) -> Vec<&'static str> {
    let mut actions = formats_for(info, path, kind);
    if kind == Kind::Video && pictures(info).any(|stream| stream.several_frames) {
        actions.extend(SPEEDS_AND_CROPS);
        if info.streams.iter().any(|stream| stream.kind == "audio") {
            actions.push("mute");
        }
    }
    if kind == Kind::Image {
        actions.extend(JOINS);
    }
    actions
}

/// What reading found of one waiting file.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// Usable: its kind and the actions whose cards apply to it.
    Usable {
        kind: Kind,
        actions: Vec<&'static str>,
    },
    /// The system would not open it, or it was not read in time (R9, R13).
    CannotRead,
    /// It opened, but holds nothing that can be converted (R10).
    NotUsable,
}

impl Outcome {
    /// The outcome of a file the probe read.
    pub fn of(info: &MediaInfo, path: &Path) -> Outcome {
        match kind(info) {
            Some(kind) => Outcome::Usable {
                kind,
                actions: actions_for(info, path, kind),
            },
            None => Outcome::NotUsable,
        }
    }
}

/// One action's card (R16, R20).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub action: &'static str,
    /// How many usable files it applies to.
    pub applies: usize,
    /// How many waiting files are usable; the card says "n of m" when they
    /// differ.
    pub usable: usize,
    /// The reason code when the engine that converts is unavailable: the
    /// card is shown and not started (R20).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unavailable: Option<&'static str>,
    /// The name proposed for the result of a join (S017-R2).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggested_name: Option<String>,
}

/// Why no card applies to a waiting file (R18).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum NoCard {
    CannotRead,
    NotUsable,
    /// Usable, but every card is ruled out, for example by R17.
    NoAction,
}

/// The cards for the waiting files, in the order of `ACTIONS`, and the
/// files no card applies to, by their place in `outcomes`, each with its
/// reason (R16 to R18, R20).
pub fn cards(
    outcomes: &[&Outcome],
    unavailable: Option<UnavailableCode>,
) -> (Vec<Card>, Vec<(usize, NoCard)>) {
    let usable = outcomes
        .iter()
        .filter(|outcome| matches!(outcome, Outcome::Usable { .. }))
        .count();
    let cards: Vec<Card> = ACTIONS
        .iter()
        .copied()
        .filter_map(|action| {
            let applies = outcomes
                .iter()
                .filter(|outcome| {
                    matches!(outcome, Outcome::Usable { actions, .. } if actions.contains(&action))
                })
                .count();
            // One image alone is nothing to join (S017-R1).
            let least = if joins(action) { 2 } else { 1 };
            (applies >= least).then(|| Card {
                action,
                applies,
                usable,
                unavailable: unavailable.map(UnavailableCode::name),
                suggested_name: None,
            })
        })
        .collect();
    let without = outcomes
        .iter()
        .enumerate()
        .filter_map(|(at, outcome)| match outcome {
            Outcome::CannotRead => Some((at, NoCard::CannotRead)),
            Outcome::NotUsable => Some((at, NoCard::NotUsable)),
            Outcome::Usable { actions, .. } => {
                let shown = cards.iter().any(|card| actions.contains(&card.action));
                (!shown).then_some((at, NoCard::NoAction))
            }
        })
        .collect();
    (cards, without)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stream: `v` a picture of one frame, `V` of several, `c` an
    /// attached cover, `a` sound, `o` anything else; the codec follows a
    /// colon.
    fn info(container: &str, streams: &[&str]) -> MediaInfo {
        MediaInfo {
            duration: None,
            container: container.into(),
            streams: streams
                .iter()
                .map(|stream| {
                    let (letter, codec) = stream.split_once(':').unwrap_or((stream, ""));
                    StreamInfo {
                        kind: match letter {
                            "v" | "V" | "c" => "video",
                            "a" => "audio",
                            _ => "other",
                        }
                        .into(),
                        codec: codec.into(),
                        width: None,
                        height: None,
                        frame_rate: None,
                        attached_picture: letter == "c",
                        several_frames: letter == "V",
                    }
                })
                .collect(),
        }
    }

    const MP4: &str = "mov,mp4,m4a,3gp,3g2,mj2";
    const MKV: &str = "matroska,webm";

    fn usable(info: &MediaInfo, path: &str) -> Outcome {
        Outcome::of(info, Path::new(path))
    }

    /// The formats the file can be converted to.
    fn formats(outcome: &Outcome) -> Vec<&'static str> {
        match outcome {
            Outcome::Usable { actions, .. } => actions
                .iter()
                .copied()
                .filter(|action| FORMATS.contains(action))
                .collect(),
            other => panic!("not usable: {other:?}"),
        }
    }

    #[test]
    fn s010_r10_kind_from_content() {
        for (container, streams, wanted) in [
            ("png_pipe", &["v:png"][..], Some(Kind::Image)),
            ("image2", &["v:mjpeg"], Some(Kind::Image)),
            ("webp_pipe", &["v:webp"], Some(Kind::Image)),
            ("gif", &["v:gif"], Some(Kind::Image)),
            ("gif", &["V:gif"], Some(Kind::Animation)),
            ("webp_anim", &["V:webp_anim"], Some(Kind::Animation)),
            ("webp_pipe", &["V:webp"], Some(Kind::Animation)),
            // Several frames in any other container: a video.
            ("apng", &["V:apng"], Some(Kind::Video)),
            (MP4, &["V:h264", "a:aac"], Some(Kind::Video)),
            (MKV, &["V:h264"], Some(Kind::Video)),
            // A one-frame picture with sound, such as a cover track: a
            // video (R10 as amended).
            (MP4, &["v:mjpeg", "a:aac"], Some(Kind::Video)),
            (MP4, &["v:h264"], Some(Kind::Image)),
            // Sound and an attached cover: audio.
            ("mp3", &["a:mp3", "c:png"], Some(Kind::Audio)),
            ("wav", &["a:pcm_s16le"], Some(Kind::Audio)),
            // Two pictures: a video.
            (MKV, &["v:h264", "v:h264"], Some(Kind::Video)),
            // Nothing to convert.
            (MKV, &["o:subrip"], None),
            ("mp3", &["c:png"], None),
        ] {
            assert_eq!(
                kind(&info(container, streams)),
                wanted,
                "{container} {streams:?}"
            );
        }
        assert_eq!(
            usable(&info(MKV, &["o:subrip"]), "x.mkv"),
            Outcome::NotUsable
        );
    }

    #[test]
    fn s010_r16_mp4_gives_seven_png_gives_two() {
        let mp4 = usable(&info(MP4, &["V:h264", "a:aac"]), "clip.mp4");
        assert_eq!(
            formats(&mp4),
            ["webm", "mov", "mkv", "gif", "webp", "png", "jpg"]
        );
        let png = usable(&info("png_pipe", &["v:png"]), "still.png");
        assert_eq!(formats(&png), ["webp", "jpg"]);
    }

    fn shown(outcomes: &[&Outcome]) -> Vec<(&'static str, usize)> {
        super::cards(outcomes, None)
            .0
            .iter()
            .filter(|card| !FORMATS.contains(&card.action))
            .map(|card| (card.action, card.applies))
            .collect()
    }

    #[test]
    fn s014_r1_cards_of_a_video() {
        let film = usable(&info(MP4, &["V:h264", "a:aac"]), "film.mp4");
        let silent = usable(&info(MKV, &["V:h264"]), "silent.mkv");
        assert_eq!(
            shown(&[&film, &silent]),
            [
                ("speed-2x", 2),
                ("speed-0.5x", 2),
                ("mute", 1),
                ("crop-1x1", 2),
                ("crop-9x16", 2),
                ("crop-16x9", 2),
            ]
        );
        // Nothing to edit in sound with a cover, an animation or sound.
        let cover = usable(&info(MP4, &["v:mjpeg", "a:aac"]), "song.mp4");
        let gif = usable(&info("gif", &["V:gif"]), "loop.gif");
        let sound = usable(&info("wav", &["a:pcm_s16le"]), "tone.wav");
        assert_eq!(shown(&[&cover, &gif, &sound]), []);
    }

    #[test]
    fn s017_r1_join_cards_need_two_images() {
        let one = usable(&info("png_pipe", &["v:png"]), "a.png");
        let film = usable(&info(MP4, &["V:h264"]), "film.mp4");
        assert!(
            shown(&[&one, &film])
                .iter()
                .all(|(action, _)| !joins(action))
        );
        assert_eq!(
            shown(&[&one, &one]),
            [("join-gif", 2), ("join-webp", 2), ("join-mp4", 2)]
        );
    }

    #[test]
    fn s010_r16_one_card_per_format_with_counts() {
        // An image and a video together: every card that fits either, each
        // saying how many files it applies to.
        let video = usable(&info(MP4, &["V:h264", "a:aac"]), "clip.mp4");
        let image = usable(&info("png_pipe", &["v:png"]), "still.png");
        let sound = usable(&info("wav", &["a:pcm_s16le"]), "tone.wav");
        let (cards, without) = super::cards(&[&video, &image, &sound], None);
        let shown: Vec<(&str, usize, usize)> = cards
            .iter()
            .filter(|card| FORMATS.contains(&card.action))
            .map(|card| (card.action, card.applies, card.usable))
            .collect();
        assert_eq!(
            shown,
            [
                ("mp4", 1, 3),
                ("webm", 2, 3),
                ("mov", 2, 3),
                ("mkv", 2, 3),
                ("gif", 1, 3),
                ("webp", 2, 3),
                ("png", 1, 3),
                ("jpg", 2, 3),
            ]
        );
        assert!(without.is_empty());
        assert!(cards.iter().all(|card| card.unavailable.is_none()));
        // No card for a format no file fits.
        let (cards, _) = super::cards(&[&image], None);
        let formats: Vec<&str> = cards.iter().map(|card| card.action).collect();
        assert_eq!(formats, ["webp", "jpg"]);
        assert!(
            cards
                .iter()
                .all(|card| card.applies == 1 && card.usable == 1)
        );
    }

    #[test]
    fn s010_r16_cards_never_offer_what_convert_refuses() {
        // Every container and stream shape in the table above, under every
        // name: no card offers a pair spec 005 refuses.
        let shapes: [(&str, &[&str]); 12] = [
            ("png_pipe", &["v:png"]),
            ("image2", &["V:png"]),
            ("image2", &["v:mjpeg"]),
            ("gif", &["V:gif"]),
            ("gif", &["v:gif"]),
            ("webp_anim", &["V:webp_anim"]),
            ("apng", &["V:apng"]),
            (MP4, &["v:mjpeg", "a:aac"]),
            (MP4, &["V:h264", "a:aac"]),
            (MKV, &["V:vp9"]),
            ("mp3", &["a:mp3", "c:png"]),
            ("wav", &["a:pcm_s16le"]),
        ];
        for (container, streams) in shapes {
            let read = info(container, streams);
            for name in ["x.mp4", "x.png", "x.gif", "x", "x.jpeg", "x.webm"] {
                let outcome = usable(&read, name);
                if matches!(outcome, Outcome::Usable { .. }) {
                    let formats = formats(&outcome);
                    let engine_kind = read.kind().expect("usable for spec 005 too");
                    for format in formats {
                        assert!(
                            mediapp_ffmpeg::allowed(engine_kind, format),
                            "{container} {streams:?} {name} -> {format}"
                        );
                    }
                }
            }
        }
        // A multi-frame picture read by the image reader is a video by its
        // content, but spec 005 converts it only as an image: the cards are
        // the formats both allow.
        let many = usable(&info("image2", &["V:png"]), "x.png");
        assert_eq!(formats(&many), ["webp", "jpg"]);
    }

    #[test]
    fn s010_r17_no_card_for_own_format() {
        let video = info(MP4, &["V:h264", "a:aac"]);
        // MP4 and MOV share a container; the extension tells them apart.
        assert!(!formats(&usable(&video, "clip.mp4")).contains(&"mp4"));
        assert!(formats(&usable(&video, "clip.mp4")).contains(&"mov"));
        assert!(!formats(&usable(&video, "clip.MOV")).contains(&"mov"));
        assert!(formats(&usable(&video, "clip.MOV")).contains(&"mp4"));
        // Other names of the family keep the MP4 card.
        for name in ["song.m4a", "clip.m4v", "phone.3gp", "noextension"] {
            assert!(formats(&usable(&video, name)).contains(&"mp4"), "{name}");
        }
        // Matroska and WebM.
        let matroska = info(MKV, &["V:h264", "a:vorbis"]);
        assert!(!formats(&usable(&matroska, "clip.mkv")).contains(&"mkv"));
        assert!(formats(&usable(&matroska, "clip.mkv")).contains(&"webm"));
        assert!(!formats(&usable(&matroska, "clip.webm")).contains(&"webm"));
        let mka = info(MKV, &["a:vorbis"]);
        assert!(formats(&usable(&mka, "song.mka")).contains(&"mkv"));
        // Pictures: by the content's codec as well as the name.
        let png = info("png_pipe", &["v:png"]);
        assert_eq!(formats(&usable(&png, "still.png")), ["webp", "jpg"]);
        // A PNG named .jpg keeps both the PNG and the JPG cards.
        assert_eq!(formats(&usable(&png, "still.jpg")), ["webp", "png", "jpg"]);
        let jpg = info("jpeg_pipe", &["v:mjpeg"]);
        assert_eq!(formats(&usable(&jpg, "photo.JPEG")), ["webp", "png"]);
        let webp = info("webp_pipe", &["v:webp"]);
        assert_eq!(formats(&usable(&webp, "still.webp")), ["png", "jpg"]);
        let gif = info("gif", &["V:gif"]);
        assert!(!formats(&usable(&gif, "moving.gif")).contains(&"gif"));
        let moving_webp = info("webp_anim", &["V:webp_anim"]);
        assert!(!formats(&usable(&moving_webp, "moving.webp")).contains(&"webp"));
        let apng = info("apng", &["V:apng"]);
        assert!(!formats(&usable(&apng, "moving.png")).contains(&"png"));
        assert!(formats(&usable(&apng, "moving.apng")).contains(&"png"));
    }

    #[test]
    fn s010_r18_files_without_card_listed_with_reason() {
        let video = usable(&info(MP4, &["V:h264", "a:aac"]), "clip.mp4");
        let text = usable(&info(MKV, &["o:subrip"]), "subtitles.mkv");
        let locked = Outcome::CannotRead;
        // Usable, but every card is ruled out: a one-format kind already
        // in that format cannot occur with the eight formats, so the
        // formats are given empty, as R17 would leave them.
        let no_action = Outcome::Usable {
            kind: Kind::Image,
            actions: Vec::new(),
        };
        let (cards, without) = super::cards(&[&video, &text, &locked, &no_action], None);
        assert_eq!(
            without,
            [
                (1, NoCard::NotUsable),
                (2, NoCard::CannotRead),
                (3, NoCard::NoAction)
            ]
        );
        // The usable count includes the file with no action.
        assert!(cards.iter().all(|card| card.usable == 2));
        assert_eq!(
            serde_json::to_value(without.iter().map(|(_, why)| why).collect::<Vec<_>>()).unwrap(),
            serde_json::json!(["not-usable", "cannot-read", "no-action"])
        );
        // Nothing usable: no card at all.
        let (cards, without) = super::cards(&[&text, &locked], None);
        assert!(cards.is_empty());
        assert_eq!(without.len(), 2);
    }

    #[test]
    fn s010_r20_unavailable_engine_card_not_started() {
        let video = usable(&info(MP4, &["V:h264", "a:aac"]), "clip.mp4");
        let (cards, _) = super::cards(&[&video], Some(UnavailableCode::Missing));
        assert_eq!(cards.len(), 13);
        assert!(cards.iter().all(|card| card.unavailable == Some("missing")));
        let json = serde_json::to_value(&cards[0]).unwrap();
        assert_eq!(
            json,
            serde_json::json!({ "action": "webm", "applies": 1, "usable": 1, "unavailable": "missing" })
        );
        // Available: no reason is sent.
        let (cards, _) = super::cards(&[&video], None);
        assert!(
            serde_json::to_value(&cards[0])
                .unwrap()
                .get("unavailable")
                .is_none()
        );
    }
}
