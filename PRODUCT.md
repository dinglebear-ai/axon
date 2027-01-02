# Product

<!-- impeccable:product-schema 1 -->
<!-- Written from the README, the code and the Aurora design system, without an interview. The principles are inferred. Correct what is wrong. -->

## Platform

web

## Users

People who want answers from things they chose to save: documentation, sites, code, videos and their own AI chats. They run Axon on their own hardware. Most use it through an AI app or the command line, and some through its apps.

They come to:

- Save a page, a site or a repository.
- Ask about it and see where the answer comes from.
- Check whether something is still being read, and why it failed.
- Do all of this from the page they have open, or from their phone.

## Product Purpose

Axon reads what a person gives it and answers questions about it. It works when they can trust an answer because its sources are right beside it.

## Positioning

Every answer says where it comes from, and what a person saves is stored on their own hardware.

## Operating Context

- There are 4 apps besides the command line: a web page in `apps/web`, a small desktop window called Palette in `apps/palette-tauri`, an extension for Chrome in `apps/chrome-extension`, and an app for Android in `apps/android`.
- Palette opens with a keyboard shortcut, takes one line, and goes away again. The Chrome extension is a narrow panel beside a page. They show the same things in very different sizes.
- Reading a large site takes minutes. People leave and come back.

## Capabilities and Constraints

- Colors, type and words for a state are shared by all apps and the command line. They are in `xtask/src/presentation/source.json`, explained in `docs/pipeline-unification/surfaces/presentation-contract.md`, and `cargo xtask presentation generate` writes them into each app.
- Each app has a contract beside that explanation, which says what it must do.
- To write an answer, Axon sends the question and the parts it found to an AI, which is Gemini unless the person sets up another. Only with a local AI does everything stay at home, so don't promise that in general.
- An answer without sources has to say that it has none.
- Words: source, page, answer, search, save, job. The commands are still called `ask`, `query` and so on, in code type.

## Brand Commitments

- The name is Axon, and `axon` for the command. The desktop window is called Palette.
- The logo shows three streams that run into one dot: many sources, one answer. Its colors are the same in every theme.
- The look and the wording follow Aurora, the design system of all Dinglebear projects.
- Plain English that someone who never ran a server understands. Whole sentences and sentence case. No emoji.

## Evidence on Hand

- `docs/development/desktop-palette-testing.md` says how to open Palette with made-up data.
- There are no testimonials, user counts or benchmarks. Don't invent any.

## Product Principles

1. Show the sources next to the answer.
2. Say what is being done and how far it is, and let people leave.
3. A failure names the source that failed and what to try.
4. The same thing has the same name in every app.

## Accessibility & Inclusion

- Text has a contrast of at least 4.5:1. Icons, edges of controls and the focus ring have 3:1.
- Everything works from the keyboard, with a visible focus.
- Color never says something alone: a word or an icon says it too.
- When people ask their system for less motion, nothing moves and nothing is lost.

This is what Aurora asks for. Nobody has checked every screen here against it yet.
