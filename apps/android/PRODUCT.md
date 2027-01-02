# Product

<!-- impeccable:product-schema 1 -->
<!-- Written from the README, the code and the Aurora design system, without an interview. The principles are inferred. Correct what is wrong. -->

## Platform

android

## Users

People who already run Axon and want it on their phone. They have a minute, one hand and maybe a slow connection.

They come to:

- Save the page they are reading.
- Ask a question and read the answer with its sources.
- See whether something they started has finished.

## Product Purpose

The Android app brings Axon to a phone. It works when saving or asking takes a few seconds.

## Positioning

It talks only to the person's own Axon server.

## Operating Context

- It needs a running Axon server that the phone can reach.
- Everything that isn't special to the phone is in the [product file of Axon](../../PRODUCT.md).

## Capabilities and Constraints

- It is made with Jetpack Compose and Material 3, and uses Aurora's parts for Android when they are there.
- Colors and sizes are in `app/src/main/java/com/axon/app/ui/theme/`. The files in `generated/` come from the shared contract.
- The [Android contract](../../docs/pipeline-unification/surfaces/android-contract.md) says what the app must do.
- Words are the same as in the other apps.

## Brand Commitments

- The name is Axon. The logo and the wording are those of Axon.
- The look follows Axon's shared contract and Aurora. The [design file of Axon](../../DESIGN.md) says how.

## Evidence on Hand

- `README.md` beside this file says how to build and test the app.
- There are no testimonials, user counts or benchmarks. Don't invent any.

## Product Principles

1. One thing on the screen at a time.
2. Follow Android's habits for going back, sharing and asking for permission.
3. Say when the server can't be reached, and keep what the person typed.

## Accessibility & Inclusion

- Everything you can press is at least 48 dp high.
- Text grows with the phone's own text size, and nothing is cut off.
- Every icon without a word has a label for TalkBack.
- Both the light and the dark theme are readable.

These are goals. Nobody has checked every screen against them yet.
