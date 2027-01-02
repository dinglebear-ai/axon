---
title: "YouTube"
created: 2026-02-23
updated: 2027-01-02
---

# YouTube

Axon reads what is said in a video, with its title and description.

```bash
axon "https://www.youtube.com/watch?v=<id>" --wait true
axon "https://www.youtube.com/playlist?list=<id>" --wait true
axon https://www.youtube.com/@<name> --wait true
```

Short addresses such as `https://youtu.be/<id>`, Shorts and channel addresses with `/channel/`, `/c/` or `/user/` work too. From a playlist or channel, Axon reads up to 500 videos and leaves out those without captions.

You don't need an account or a key.

## What you need

The program `yt-dlp`. The Docker image has it. Elsewhere:

```bash
# Linux
curl -L https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_linux -o ~/.local/bin/yt-dlp
chmod +x ~/.local/bin/yt-dlp

# macOS
brew install yt-dlp

yt-dlp --version
```

If it is somewhere else, set `AXON_YTDLP` to its path.

## What doesn't work

- **Videos without automatic English captions.** Axon uses only those. Captions that somebody wrote by hand aren't used.
- **Private videos and ones with an age limit.** One of them in a playlist stops the whole playlist.

## When something doesn't work

- `yt-dlp is not installed or not on PATH`: see above.
- `yt-dlp produced no indexable videos`: the video probably has no automatic English captions. `yt-dlp --list-subs <url>` shows which there are.
- It worked before and now fails: YouTube changes often. Get the newest `yt-dlp`.
- YouTube says you ask too often: wait a while.

`yt-dlp` gets 300 seconds for a video.

## For developers

[Fetching](../../../crates/axon-adapters/src/youtube/acquire.rs) runs `yt-dlp` and removes times, tags and repeated lines from the captions. Addresses are read in 2 places that have to agree: [axon-route](../../../crates/axon-route/src/youtube.rs) decides that it is YouTube, and [target.rs](../../../crates/axon-adapters/src/youtube/target.rs) says what to fetch. Playlists are read 4 videos at a time. The fields stored with each passage start with `yt_` and are in the [fields reference](../../reference/sources/metadata-payload.md).
