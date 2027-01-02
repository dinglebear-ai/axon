---
title: "Web pages"
created: 2026-07-15
updated: 2027-01-02
---

# Web pages

```bash
axon https://example.com/docs                 # the whole site, from this page on
axon https://example.com/docs --scope page    # only this page
axon scrape https://example.com/page          # only this page, and show its text
```

For a whole site, Axon follows the links and also uses the site's own list of pages (its sitemap). It opens pages that need JavaScript in Chrome. On a large site, set `--max-pages` and `--max-depth`, or it can take very long.

Everything it reads can be searched afterwards. To only see the text, add `--skip-embed`.

## Be gentle with a site

2 settings in `config.toml` make Axon read slowly:

- `crawl.respect-robots` follows the rules a site gives in its `robots.txt`.
- `providers.fetch.delay-ms` waits between pages.

With either one, Axon reads one page at a time from each site, stops when the site says no, and doesn't use its special readers for well-known sites. Older versions ignored both settings, so check them if you set them long ago.

With `respect-robots`, Axon doesn't read a site whose `robots.txt` it can't get. If a site asks for more than 60 seconds between pages, the job fails with `web.robots.crawl_delay_too_long`. Axon remembers the rules and the waiting time for 1 hour after it last used the site.

## Keep away from certain hosts

`exclude_hosts` is an option of the REST API and MCP, with names of computers that Axon must not contact. **To be sure, also use the render mode `http`.** Chrome checks the page, where it is sent on to, and what the page loads, but not WebSockets or parts of a page that run in a process of their own.

If a page leads to such a host, you see `web.render.empty` from Chrome and `web.fetch.excluded_host` otherwise.

## PDFs

Axon stores a PDF as plain text and keeps its lines and columns.

- **You need `pdftotext`.** The container has it. Elsewhere, install `poppler-utils` (Debian, Ubuntu, Fedora) or `poppler` (Homebrew).
- **The limit is 25 MiB**, even if `max-page-bytes` is lower.
- **Downloads may take 120 seconds** if the address ends in `.pdf`. Others get the normal time.
- On Linux, reading a PDF may use up to 2 GiB of memory.

Axon can't read text in pictures. Scans, files with a password and broken files are skipped with a warning that starts with `web.pdf`. If only some pages have no text, the rest is stored, and `web.pdf.pages_without_text` says which pages are missing.

## Keep the original HTML

With the format `html` or `rawHtml`, Axon stores the whole page. `root_selector` and `exclude_selector`, which normally pick out parts of a page, do nothing then.
