# laterna-show-music

**Everything about a show's one music player: its playlist, what plays next, how one song follows another, and the
outputs songs are heard on.**

Values in and out: no thread, no lock, no device, no file. The show clock's seconds come in as an argument; what is known
of a sound file is a port (`MusicFiles`).

## The music player, briefly

Before a show, in the breaks and behind a talk there is music. The player has one **playlist** and goes through it
whatever the pictures show:

```text
 seconds        0                    100                   185  187
 a.mp3          ┃ ··················· ┃                                 over: the next one follows without a gap
 b.mp3                                ┃ ················· ▞▞ ┃          "next" is pressed: they are heard together
 c.mp3                                                    ▞▞ ·······     for 2 seconds (CROSSFADE)
```

A song is a file in the show's folder `music`, or `<folder>/<path>` in a linked one. A **sound output** is one channel of a
sound device with a name ("PA L"). It is the show's, or a **monitor** that only the timeline editor is heard on.

## Core Idea

What is kept is a plain value, the `Playlist`: the songs, the one it stands at, the volume. `Music` owns it while the show
runs and is the only one that changes it:

```text
 command(MusicCommand, now) ──► Music ──► view(now): MusicView       for the pages and controllers
 set_held_by(timeline)      ──►   │   ──► playing(): PlayingMusic    for the sound, the songs' loader and the beat
 settle(now)                ──►   │   ──► playlist(): Playlist       kept, to stand there next time
                                  └──► MusicFiles::file(name)        how long it is, whether it is read
```

`PlayingMusic` says ahead which songs are heard from when to when on the show clock (`MusicRun`s). The threads work out the
rest from it and the time, so nobody has to tell them when a song begins.

- **One music at a time.** While a timeline on air plays its songs (`set_held_by`), no music starts. When music starts
  (`take_started`), the caller fades the timelines out.
- A song that cannot be played is left out; one that is not read yet starts as soon as it is.

## Input

`MusicCommand`s: play, pause, fade out, next, choose, seek, and the changes of the playlist. As JSON:

```rust
use laterna_show_music::{MusicCommand, MusicSongId};

let choose: MusicCommand = serde_json::from_str(r#"{"do": "chooseSong", "song": 3}"#).unwrap();
assert_eq!(choose, MusicCommand::ChooseSong { song: MusicSongId(3) });
```

`settle(now)` in every round of the command loop: what the time brings.

## Output

Which outputs a song's channels go to, if nobody chose:

```rust
use laterna_show_music::{Playlist, SoundOutputs};

let outputs = SoundOutputs::default(); // left and right of the system's output
assert_eq!(outputs.usual(1).len(), 1);
assert_eq!(outputs.usual(1)[0].len(), 2); // one channel: on both sides
assert_eq!(Playlist::default().outputs(&outputs).len(), 2);
```

With the feature `ts` the types with JSON have TypeScript bindings (ts-rs).

## Example

Two songs, one after the other, and a timeline that keeps the player silent:

```rust
use std::sync::Arc;

use laterna_show_music::{Music, MusicCommand, MusicFile, MusicFiles, MusicTransport, Playlist};
use laterna_show_types::time::ShowSeconds;

/// Every file is read, and 100 seconds long.
struct AllRead;
impl MusicFiles for AllRead {
    fn file(&self, _: &str) -> Option<MusicFile> {
        Some(MusicFile { seconds: Some(100.0), is_read: true })
    }
}

let mut music = Music::new(Playlist::default(), Arc::new(AllRead));
music.command(MusicCommand::AddSongs { files: vec!["a.mp3".into(), "b.mp3".into()] }, ShowSeconds(0.0)).unwrap();

// Play at second 10 of the show clock: the sound device gets a tenth of a second.
music.command(MusicCommand::PlayMusic, ShowSeconds(10.0)).unwrap();
assert_eq!(music.playing().heard(ShowSeconds(50.0)).unwrap().file, "a.mp3");

// Shortly before its end the threads know what follows, and when.
music.settle(ShowSeconds(109.5));
assert_eq!(music.playing().runs[1].begins(), music.playing().runs[0].end());

// It fades out, then it stands. While a timeline on air plays its songs, it does not start.
music.command(MusicCommand::FadeOutMusic, ShowSeconds(109.6)).unwrap();
music.settle(ShowSeconds(120.0));
assert_eq!(music.view(ShowSeconds(120.0)).transport, MusicTransport::Stopped);
music.set_held_by(Some("video/evening".into()));
assert!(music.command(MusicCommand::PlayMusic, ShowSeconds(121.0)).is_err());
```
