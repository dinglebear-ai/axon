//! YouTube addresses: one video, a playlist or a channel.
//!
//! The YouTube adapter's `parse_youtube_target` reads the same addresses.
//! An address that is missing here is routed to the web adapter instead.

use crate::canonical::{CanonicalSource, basic, normalized_url};
use crate::provider_host::is_youtube_host;
use axon_api::{SourceKind, SourceScope};
use url::Url;

pub(crate) fn canonical_youtube(raw: &str) -> Option<CanonicalSource> {
    let url = normalized_url(raw)?;
    let host = url.host_str()?.trim_start_matches("www.");
    if host == "youtu.be" {
        return video(url.path().trim_start_matches('/'));
    }
    if !is_youtube_host(host) {
        return None;
    }
    let mut segments = url.path_segments()?.filter(|segment| !segment.is_empty());
    let first = segments.next()?;
    match first {
        "watch" => video(&query_value(&url, "v")?),
        "playlist" => playlist(&url),
        "embed" | "shorts" | "v" => match segments.next()? {
            "videoseries" if first == "embed" => playlist(&url),
            id => video(id),
        },
        "channel" => list("channel", segments.next()?, SourceScope::Channel),
        "c" | "user" => list(
            "channel",
            &format!("{first}/{}", segments.next()?),
            SourceScope::Channel,
        ),
        handle if handle.len() > 1 && handle.starts_with('@') => {
            list("channel", handle, SourceScope::Channel)
        }
        _ => None,
    }
}

fn playlist(url: &Url) -> Option<CanonicalSource> {
    list(
        "playlist",
        &query_value(url, "list")?,
        SourceScope::Playlist,
    )
}

fn query_value(url: &Url, name: &str) -> Option<String> {
    url.query_pairs()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.into_owned())
}

fn video(id: &str) -> Option<CanonicalSource> {
    (!id.trim().is_empty()).then(|| {
        basic(
            format!("youtube://video/{id}"),
            SourceKind::Youtube,
            SourceScope::Video,
            "youtube",
            id,
            "resolved as YouTube video source",
        )
    })
}

fn list(kind: &str, id: &str, scope: SourceScope) -> Option<CanonicalSource> {
    (!id.trim().is_empty()).then(|| {
        basic(
            format!("youtube://{kind}/{id}"),
            SourceKind::Youtube,
            scope,
            "youtube",
            id,
            "resolved as YouTube playlist or channel source",
        )
    })
}

#[cfg(test)]
#[path = "youtube_tests.rs"]
mod tests;
