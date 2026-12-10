# DeckLink SDK headers (vendored)

The `Mac/include` and `Linux/include` folders of the Blackmagic DeckLink SDK 16.6
(`Blackmagic_DeckLink_SDK_16.6.zip`, sha256 `b96777b6371f3f9e01a5ebef0bc790f180e35d06fe47e98046c787934016408e`), copied unchanged by `mise run decklink:sdk` (tools/decklink-sdk.ts).

Licence: each file carries Blackmagic's notice, which allows use, distribution and sub-licensing as long as the
notice stays in every copy. Clause 0.1 of the SDK EULA exempts these include folders from the EULA's
redistribution limits; the rest of the SDK (samples, docs) is not vendored. "DeckLink" is a Blackmagic Design
trademark.

At run time the player loads the driver (Desktop Video) through DeckLinkAPIDispatch.cpp; without it, DeckLink
outputs report that no driver is installed. Install Desktop Video 16.6 or newer on playout machines.

To update: download a newer SDK zip into .deps/decklink-sdk/ and run `mise run decklink:sdk`.
