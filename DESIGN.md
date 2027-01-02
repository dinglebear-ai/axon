---
name: Axon
description: "One look for Axon's web page, desktop Palette, Chrome extension and command line."
---

# Design System: Axon

## Overview

Axon is one product in several sizes: a web page, a one-line window, a side panel, a phone and a terminal. What holds them together are the same words, the same states and the same colors. A person types or taps one thing, and the answer comes with its sources.

The look is [Aurora](https://github.com/dinglebear-ai/aurora), which all Dinglebear projects share. This file says only what is special here. If the two disagree, Aurora is right.

| For | Read |
| --- | --- |
| The rules of the design | [Aurora's design guide](https://github.com/dinglebear-ai/aurora/blob/main/DESIGN.md) |
| Every color and its job | [Aurora's color list](https://github.com/dinglebear-ai/aurora/blob/main/design/colors.json) |
| Logos, tool icons, banners | [Logos and icons](https://github.com/dinglebear-ai/aurora/blob/main/docs/logos-and-icons.md) |
| How to write | [How we write](https://github.com/dinglebear-ai/aurora/blob/main/docs/writing.md) |

## Where it stands today

Axon follows Aurora, but an older one. The shared values in `xtask/src/presentation/source.json` still have darker blue-green surfaces, violet for what an AI does, large corners, and the fonts Inter and JetBrains Mono. Aurora has since moved to navy surfaces, orange for what an AI does (`axon-orange`), smaller corners, IBM Plex Sans and Geist Mono, and a pink main button.

To bring it up to date, change `source.json` and the contract that explains it, `docs/pipeline-unification/surfaces/presentation-contract.md`, then run `cargo xtask presentation generate`, and update the copies of `aurora.css` in the apps in the same change. That touches every app and needs new versions of them, so it is a project of its own.

Until that change is made, a small fix keeps to what is on the screen. Don't restyle half a page in passing, and don't type a new color by hand.

## Colors

The logo has 4 colors of its own: navy `#0f2a3d`, white `#eaf6fc`, blue `#29b6f6` and pink `#f9a8c4`. They stay the same in every theme and are for the logo only.

Use the generated `--axon-*` names, or the `--aurora-*` names where an app has them. Never edit a file that says it is generated, and never type a value.

## Typography

Use the font and size names from the contract. Code type is for commands, addresses and code, and not for answers.

## Layout

| App | Shape |
| --- | --- |
| Web page | Several pages, for looking after Axon at a desk |
| Palette | One input line that grows when there is an answer |
| Chrome extension | One narrow column beside a page |
| Android | One thing at a time, with large things to press. It has its own [`PRODUCT.md`](apps/android/PRODUCT.md), because it follows Android's habits |

Start from the smallest shape. What doesn't fit in Palette is probably not the main thing.

## Components

- **Logo.** It shows three streams that run into one dot: many sources, one answer. `assets/brand/icon.svg` is the source, and `assets/README.md` lists every size.
- **Answer.** Text first, then its sources as links with a title and a site.
- **Job.** What is being read, how far it is and what went wrong, in words.
- **State.** The words and colors come from the contract, and are the same everywhere.
- **Parts in Palette.** Use what is in `apps/palette-tauri/src/components/`. Its `CLAUDE.md` has the rules.
- **Tool icons.** One [Lucide](https://lucide.dev) icon per kind of tool, in `assets/icons/`. `crates/axon-mcp/src/server/icons.rs` picks one.
- **Banner and GitHub preview.** `assets/brand/banner.png` and `.github/social-preview.png`. The second one is uploaded by hand in the repository settings.

## Words

Write for someone who has never run a server. If a friend would ask "what's that?", pick another word.

- Say what happened, then what to do about it.
- Sentence case for headings. Numerals for counts. No exclamation marks, no emoji and no slogans.
- Don't use operator, upstream, endpoint, credential, capability, expose, provision, invalid or execute. Say admin or you, server or the name of the service, address, key or password, what it can do, offer, set up, not right, and run.
- Keep a technical word where it is a real name, such as a command, a setting or a file, and show it in code type.

## Do's and Don'ts

- Do check a change in every app that shows it.
- Do change a shared value in `source.json` and the contract, and generate the rest.
- Don't give one app a color, a word or an icon that the others don't have.
- Don't show a color without a word or an icon that says the same.
- Don't add a number, a quote or a made-up result that looks real.
