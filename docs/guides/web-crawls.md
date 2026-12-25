---
title: "Web Sources"
created: 2026-07-15
updated: 2026-07-30
---

# Web Sources
Last Modified: 2026-07-15

Web acquisition is handled through the unified source pipeline.

## Site Scope

Use site or docs scope for multi-page acquisition:

```text
axon https://example.com/docs --scope site
```

The web adapter owns URL discovery, render-mode behavior, sitemap backfill,
manifest items, document preparation, and embedding handoff.

## Page Scope

Use page scope or the retained `scrape` command for exactly one page. Page
scope does not fan out to sibling links or sitemap-discovered pages.

## Polite Reading

`crawl.respect-robots` and `providers.fetch.delay-ms` in `config.toml` now take
effect for web sources. Earlier versions ignored them, so check them if you
already have them set. Either one makes Axon read one page at a time per site,
stop when the site refuses, and skip vertical extractors.

With `respect-robots`, a site whose robots.txt cannot be read is not read. A
Crawl-delay above 60 seconds fails the site with
`web.robots.crawl_delay_too_long`. Axon remembers both for one hour after its
last request to the site.

## Excluded Hosts

`exclude_hosts` lists hosts that must not be contacted. For a strict guarantee,
use render mode `http`. Chrome filters the page, its redirects and what the page
itself loads, but not WebSockets, or frames and workers that it runs in a
separate process. A page that Chrome sees redirected to an excluded host reports
`web.render.empty`; other render modes report `web.fetch.excluded_host`.

## PDFs

A PDF is indexed as plain text that keeps its lines and columns. It is
recognized by a `.pdf` path, an `application/pdf` type or its leading bytes.
PDFs up to 25 MiB are read even when `max-page-bytes` is lower. The longer
120-second download timeout applies only to addresses ending in `.pdf`; other
PDFs get the normal request timeout. This needs `pdftotext` on `PATH`: the
container image includes it; elsewhere install `poppler-utils` (Debian, Ubuntu,
Fedora) or `poppler` (Homebrew). On Linux it runs under `prlimit` (util-linux)
with a 2 GiB memory limit.

Scans without a text layer, password-protected files and broken files are
reported as `web.pdf.*` warnings and not indexed. There is no OCR.
When only some pages lack text, the rest is indexed and
`web.pdf.pages_without_text` lists the pages that are missing.

## Output

Clean content may be returned or written according to output policy, while
embedding is enabled by default unless the caller opts out.

With format `html` or `rawHtml`, the stored content is the whole page;
`root_selector` and `exclude_selector` do not filter it.
