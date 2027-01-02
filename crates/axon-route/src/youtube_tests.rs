use super::*;

fn resolved(raw: &str) -> Option<(String, SourceScope)> {
    canonical_youtube(raw).map(|source| (source.canonical_uri, source.default_scope))
}

#[test]
fn every_way_to_write_a_video_is_the_same_source() {
    for raw in [
        "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
        "https://m.youtube.com/watch?v=dQw4w9WgXcQ&list=PLabc123",
        "https://youtu.be/dQw4w9WgXcQ",
        "https://www.youtube.com/shorts/dQw4w9WgXcQ",
        "https://www.youtube.com/shorts/dQw4w9WgXcQ?list=PLabc123",
        "https://www.youtube.com/embed/dQw4w9WgXcQ",
        "youtube.com/shorts/dQw4w9WgXcQ",
        "https://www.youtube.com/v/dQw4w9WgXcQ",
    ] {
        assert_eq!(
            resolved(raw),
            Some((
                "youtube://video/dQw4w9WgXcQ".to_string(),
                SourceScope::Video
            )),
            "{raw}"
        );
    }
}

#[test]
fn playlists_and_channels_go_to_youtube_and_not_to_the_web() {
    for (raw, uri, scope) in [
        (
            "youtube.com/playlist?list=PLabc123",
            "youtube://playlist/PLabc123",
            SourceScope::Playlist,
        ),
        (
            "https://www.youtube.com/embed/videoseries?list=PLabc123",
            "youtube://playlist/PLabc123",
            SourceScope::Playlist,
        ),
        (
            "https://www.youtube.com/playlist?list=PLabc123",
            "youtube://playlist/PLabc123",
            SourceScope::Playlist,
        ),
        (
            "https://www.youtube.com/@SomeHandle",
            "youtube://channel/@SomeHandle",
            SourceScope::Channel,
        ),
        (
            "https://www.youtube.com/@SomeHandle/videos",
            "youtube://channel/@SomeHandle",
            SourceScope::Channel,
        ),
        (
            "https://www.youtube.com/channel/UCabc123",
            "youtube://channel/UCabc123",
            SourceScope::Channel,
        ),
        (
            "https://www.youtube.com/c/SomeChannel",
            "youtube://channel/c/SomeChannel",
            SourceScope::Channel,
        ),
        (
            "https://www.youtube.com/user/SomeUser",
            "youtube://channel/user/SomeUser",
            SourceScope::Channel,
        ),
    ] {
        assert_eq!(resolved(raw), Some((uri.to_string(), scope)), "{raw}");
    }
}

#[test]
fn other_pages_stay_web_pages() {
    for raw in [
        "https://www.youtube.com/",
        "https://www.youtube.com/about",
        "https://www.youtube.com/playlist",
        "https://www.youtube.com/watch",
        "https://www.youtube.com/@",
        "https://youtube.com.example.com/@SomeHandle",
        "https://example.com/playlist?list=PLabc123",
    ] {
        assert_eq!(resolved(raw), None, "{raw}");
    }
}
