---
title: "Reddit"
created: 2026-02-23
updated: 2027-01-02
---

# Reddit

```bash
axon r/rust --wait true
axon https://www.reddit.com/r/rust/comments/<id>/<title>/ --wait true
```

## Before you start

Reddit wants to know which program is asking. Make an app in your [Reddit settings](https://www.reddit.com/prefs/apps), and put its 2 values in `~/.axon/.env`:

```bash
REDDIT_CLIENT_ID=...
REDDIT_CLIENT_SECRET=...
```

Axon doesn't sign in as you, so it only sees what everybody can see.

## What it reads

| You give | You get | What is missing |
|---|---|---|
| A subreddit | The 100 posts that are hot right now | Older posts, and the comments |
| A thread | The post with up to 100 comments, 10 answers deep | Comments that Reddit hides behind "more" |

Pages that a post links to aren't read. Give Axon their addresses yourself.

## Reading it again

Run the same command again to add new posts and update changed ones. **Axon never removes a post because it is no longer hot.** To remove a source, use `axon prune`.

Scores and comment counts are from the time Axon read them.

## When something doesn't work

- `Reddit API credentials are required`: one of the 2 values is missing.
- Reddit says you ask too often: wait before you try again. Axon doesn't do that by itself.
- `axon jobs events <job_id>` shows at which step a job failed.

## For developers

One request may take 60 seconds and return 16 MiB. [Fetching](../../../crates/axon-adapters/src/reddit/acquire.rs), [the adapter](../../../crates/axon-adapters/src/reddit.rs), [reading the answer](../../../crates/axon-adapters/src/reddit/dump.rs) and [the stored fields](../../../crates/axon-adapters/src/reddit/metadata.rs) are separate files. Shared rules for fields are in the [fields reference](../../reference/sources/metadata-payload.md). Tests are in [reddit_tests.rs](../../../crates/axon-adapters/src/reddit_tests.rs) and [acquire_tests.rs](../../../crates/axon-adapters/src/reddit/acquire_tests.rs).
