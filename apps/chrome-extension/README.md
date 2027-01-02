# Axon Chrome extension

Use Axon on the page you have open. The side panel lists everything Axon can do: save a page, save the whole site, search what you saved, or ask a question about it. The answer appears in the panel.

You need a running [Axon server](../../docs/guides/quickstart.md). Chrome doesn't offer the extension in its store yet, so you load it from this folder.

## Load it

1. Open `chrome://extensions`.
2. Turn on **Developer mode**.
3. Click **Load unpacked** and pick this folder, `apps/chrome-extension`.
4. Open the extension's **Options** and fill in the address of your Axon server and its token. For Axon on the same computer, the address is `http://127.0.0.1:8001`.
5. Click the toolbar icon, or press **Ctrl+Shift+Space** (**Command+Shift+Space** on a Mac).

There is nothing to build: the extension is plain HTML, CSS and JavaScript.

The address that is filled in at first, `http://198.51.100.4:8001`, is only an example and leads nowhere. Replace it with your own.

## Package it

For a distributable ZIP (sharing or Chrome Web Store upload):

```bash
./package.sh   # -> dist/axon-<version>.zip
# or: just package-extension
```

The version is read from `manifest.json`. Runtime assets live under this
extension directory as real files so release-please sees Chrome release changes
inside one package path. `package.sh` ships the runtime files and copies the
referenced assets into the staging directory, omitting dev-only files
(`README.md`, `package.sh`).

## Release it

The planned shape of this app is in the [extension contract](../../docs/pipeline-unification/surfaces/chrome-extension-contract.md).

The extension uses release-please. Merge the feature change without manually
editing version files. Review and merge the generated Chrome release PR;
release-please creates the matching tag and GitHub Release, then dispatches
`chrome-extension-release` with `publish=true` to attach the ZIP and checksum.

A manual workflow dispatch without `publish=true` builds a run artifact only.
Publishing requires a matching existing release tag and GitHub Release. Direct
tag pushes are not the normal release trigger.

## What the side panel shows

- At the top: whether Axon answers (a green or a red dot), its address, and a button for the settings.
- **This page**: the address of the open tab, with the buttons **Scrape** and **Index site**.
- All actions in groups, with a color for what they do: cyan reads, orange starts work that runs in the background, and rose asks an AI model. Background work also carries an `ASYNC` badge.
- When you pick an action, you can change its address or question first. Then you see the result, such as search hits, a saved document, a list of addresses or a screenshot.

The side panel and the popup share the address and token that you set in Options. Chrome keeps them in `chrome.storage`.

## Right-click menu

Right-click a page, a link or selected text:

- **Scrape with Axon (copy markdown)** reads the page or link and copies its text as Markdown.
- **Index this site with Axon** saves the whole site.
- **Ask Axon about "…"** asks about the text you selected.

The first 2 work in the background and tell you with a Chrome notification and a badge on the icon. Ask opens the side panel to show the answer. Copying goes through a small hidden page (`src/background/offscreen.html`), since the background script can't reach the clipboard.

## Agent OS regression

Run the end-to-end Windows/Chrome smoke test from the repo root:

```bash
scripts/test-chrome-extension-agent-os.sh
```

The harness packages the current extension, serves the zip plus local Axon config
to `agent-os`, installs the latest Windows `axon.exe`, loads the extension into
Chrome, configures it, runs the installed Scrape/Crawl handlers, then verifies
clipboard markdown and `axon status`/`crawl list` output. The native Chrome
context menu itself is not clicked because Windows-MCP cannot currently select
Chrome's native right-click menu reliably; the test calls the exact extension
background handlers that the context menu dispatches.

## The popup

The toolbar popup is an older chat window where you type commands. It can also:

- Save a page or a whole site (`POST /v1/sources` with `scope: "page"` or `scope: "site"`) and follow the work (`GET /v1/jobs/{job_id}`).
- Save every page you visit, if you turn that on in Options. It saves the same address at most once every 24 hours.
- Cancel a crawl, sum up a page, list the pages of a site, and ask a question.

## Sign-in

Axon needs no token when it listens only on its own computer and no sign-in is set up. In all other cases, paste the value of `AXON_HTTP_TOKEN` into the token field in Options. The extension sends it like this:

```http
Authorization: Bearer <token>
```

Chrome doesn't let extensions run on some pages, such as `chrome://extensions` and the Chrome Web Store.

## Files

| File | Purpose |
|---|---|
| `manifest.json` | MV3 manifest (side panel, options, background, context menus, command) |
| `src/background/background.js` | service worker: side-panel behavior, context menus, auto-scrape |
| `src/background/offscreen.html` + `offscreen.js` | offscreen document for clipboard writes |
| `src/auth/host-permissions.js` | per-origin optional host permission helper |
| `src/redaction/capture-redaction.js` | client-side pre-redaction + blocked-scheme guard |
| `src/sidepanel/sidepanel.html` | side-panel launcher entry |
| `src/styles/aurora.css` | Aurora design tokens (dark-first, `.light` remap) |
| `src/sidepanel/launcher.css` | launcher layout + the `ext-*` styles from the design |
| `src/sidepanel/launcher-icons.js` | lucide-style icon set + the Axon neuron mark |
| `src/sidepanel/launcher-data.js` | the action catalog + tone helpers |
| `src/sidepanel/launcher-render.js` | DOM renders for each action result + response normalizers |
| `src/sidepanel/launcher.js` | controller: config, `/v1/*` requests, browse → run → doc flow |
| `src/popup/popup.html` + `popup-*.js` | toolbar popup (command chat) |
| `src/options/options.html` + `options.js` | server URL + token settings |
| `package.sh` | build a distributable zip: see [Package it](#package-it) |
