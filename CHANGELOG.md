# Changelog

Every notable change to KeyUp. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). While the version starts with 0, a new minor version can change settings and the song format.

## [Unreleased]

## [0.3.7-spotify.9] - 2027-01-02

### Added
- "Cast to TV" works in every browser, including Firefox and Safari, and on phones. The server finds devices with Google Cast and starts the stage there.
- Any other TV, game console or tablet can become the stage without typing a PIN: open `/tv` on it and choose its code with the cast button. It gets the rights of a member, never those of the owner.
- Duets: the start screen shows the first line of each singer, and "Swap parts" exchanges them.
- Duets: "Who sings what", on the start screen and in the menu of a song, corrects single lines for one of the singers or both. It is saved with the song.
- Duets: the results show how well the lines were sung that belong to both.
- Jellyfin plugin 1.2.0: the videos name the singer whenever it changes, and lines for both say "Together". Videos of duets are made again.

### Changed
- Lines that both sing have a color and the label "Together" on the stage. In the standard theme they were white, like lines that nobody had sung yet.
- In a duet, words that are still to come are tinted in the color of their singer.
- Two people who choose a duet sing its own parts, also if they took turns line by line the last time. Lines you divide yourself start from these parts as well.

### Fixed
- A device whose sign-in had ended could show "Can't connect" instead of the page.
- `GET /me` with the API token of an owner said that the token has the role of an owner.
- The settings page of the Jellyfin plugin could empty a field that was filled in right after it opened.

## [0.3.7-spotify.8] - 2027-01-02

### Added
- Who sings which line of a duet is now looked up at [LRC.red](https://lrc.red) and [Better Lyrics](https://betterlyrics.org), which also know the lines that both sing. That works even if the lyrics themselves come from another source. It can be turned off in Settings → Import. For a song that is already in the library, choose Reprocess → Search lyrics again and time them.

## [0.3.7-spotify.7] - 2027-01-02

### Added
- "Cast to TV" at the top of the page: in Chrome on the host computer, it opens the stage on a TV while the computer stays the remote. It also explains how to cast from the menu of the browser.
- Servers for macOS and Linux (x64 and ARM) are built for every release.

### Fixed
- Songs could only be played on the host computer itself or over HTTPS. On every other address, such as `http://192.168.1.20:7800` on a TV, a tablet or another computer, the stage said that the audio file was missing. Songs now play there too; microphones of that device still need HTTPS.

## [0.3.7-spotify.6] - 2027-01-02

### Fixed
- A song that waited in the queue without an open stage could not be sung from the songs page: the main button only added it again and the play button was greyed out. Both now open the stage.
- Duets: when a lyrics source only names one singer per line, the separated voices now decide which lines both sing and correct the lines that the source gets wrong. Lines changed by hand stay as they are. For songs that are already in the library, choose "Reprocess" with the timing.

## [0.3.7-spotify.5] - 2027-01-02

### Added
- Karaoke in every Jellyfin app: the plugin (1.1.0) can make videos of the songs, with the lyrics in the picture, one audio track without vocals and one with them, and puts them in a library of their own. See [jellyfin/README.md](jellyfin/README.md).
- Duets: when the lyrics that fit best do not say who sings which line, this is taken from the other sources that were found for the song. For songs that are already in the library, choose "Reprocess" with the lyrics.
- One command installs and updates the server on Linux, for example on a mini PC. See [docs/INSTALL.md](docs/INSTALL.md#linux-server-or-mini-pc).
- The karaoke page in Jellyfin shows the singers of a duet in colours.

### Fixed
- The Jellyfin instructions now say that a new plugin only appears under "Available".

## [0.3.7-spotify.4] - 2027-01-01

### Added
- Lyric styles: Glow, Neon and Rainbow, with sparks at the word being sung. Glow is the new default; "Classic" is the look from before.
- Animated stage backgrounds: Aurora, Stars, Synthwave and Soft lights. They move with the beat and can be chosen on the stage under "Display" or in the settings under "Appearance".
- A plugin for Jellyfin 10.11 and 12: timed lyrics in Jellyfin's player, and a karaoke page inside Jellyfin. See [jellyfin/README.md](jellyfin/README.md).
- The import page has a button to connect Jellyfin, Plex or Navidrome while no music server is connected.

### Changed
- Lyric style and background come first in the "Display" panel of the stage.

## [0.3.7-spotify.3] - 2027-01-01

### Added
- Spotify albums and public playlists. Every song is matched to a YouTube video, and you choose which ones to import. Spotify only shares the first part of long playlists.

### Changed
- Spotify links: a video without lyrics in the picture is preferred when it fits about as well, so that the lyrics are not shown twice.

## [0.3.7-spotify.2] - 2027-01-01

### Changed
- The app is called Karaoke Anything. The repository is now `lawmurf-tech/karaoke-anything` and the Docker image `ghcr.io/lawmurf-tech/karaoke-anything`. Nothing else changed.

## [0.3.7-spotify.1] - 2027-01-01

The first version of this copy, based on KeyUp 0.3.7.

### Added
- Spotify links to single songs, on the "Songs" and "Import" pages. The title, artist and length come from Spotify, the sound from the YouTube video that fits best. On the "Import" page you can choose another video, and a notice appears when the version may be wrong.

## [0.3.7] - 2026-12-31

### Added
- Settings and setup: one slider for speed against quality, with five steps, and one for the video memory that KeyUp may use. Both show how long a song takes. The time is estimated from the model of the graphics card, measured after the models were downloaded, and corrected with the songs you process.
- "Faster" and "Fine" are new steps between the old choices.

### Changed
- "Balanced" uses the cleaner separation model and the most accurate pitch model, and still runs with 4 GB of video memory. The old "Balanced" is now "Fastest"; the old "Fast" shows as "Custom" until you choose a step.
- "Fine" and "Best" can be chosen with 6 GB of video memory.
- On a Mac, `KARAOKE_MPS=0` is the only way to keep the GPU free. The fastest step uses it as well.

### Fixed
- Graphics cards that are too old for the current PyTorch, such as the GTX 10 series: KeyUp uses the processor and says why. Importing failed on them before.
- Computers with several NVIDIA cards use the one that suits the models best.
- Furigana sits over the word, not over the brackets and punctuation next to it. Songs already in the library look right without processing them again ([#28], [@torridfish]).

## [0.3.6] - 2026-12-31

### Changed
- The best separation model needs about 0.5 GB less video memory and is a little faster, with the same result.
- Separation starts with less free video memory and then works in shorter pieces, so songs wait less for games and browsers.
- Songs that were ended early move to the front of "Recently sung" when a score was kept, and count as sung if only the outro was cut ([#27], [@Koios1143]).

### Fixed
- Graphics cards with 4 GB: the balanced models can be chosen. Every choice was blocked because the memory that the models need was estimated too high.

## [0.3.5] - 2026-12-31

### Changed
- Result page: select a line to play the recording from there on; play and pause stay at the bottom of the page ([#23], [@Koios1143]).

### Fixed
- The pitch map on the result page stays where you moved it while a recording plays; "Back to playback" follows the recording again ([#19], [@Koios1143]).
- iPhones: "Listen to recording" starts with one press, and recordings are heard with the ring switch on silent ([#21], [@Koios1143]).
- The button that stops a recording says "Pause playback" ([#20], [@Koios1143]).
- iPhones: no more black blocks behind the judgements on the stage ([#26], [@Koios1143]).
- Reprocess, and turning a Simple song into a Full one, use the computer that processes songs, and wait for it while it is off. On a computer without models they ended at once and changed nothing ([#24]).
- The suggested key takes into account that a song can be sung an octave lower or higher, so it is no longer -6 for most songs of a higher voice ([#25]).

## [0.3.4] - 2026-12-30

### Added
- Choose where the models are kept, for example on another drive: during the first setup, or later in Settings → Models. Models that are already downloaded and the Python environment move along.
- Search the lyrics of a song in the library again: Reprocess on the page of the song.

### Fixed
- Lyrics no longer run ahead after a pause in the middle of a line when the lyrics source left that pause out.
- Japanese readings: a kanji that stands alone is read as a word of its own (水 as mizu, not sui), numbers are read together with what they count (三本 sanbon, 三日 mikka), and 々 repeats the sound before it.
- Japanese readings: romaji that a lyrics site made by machine are only used if the recording agrees, readings written over the words count from every source, and a word is read the same way all through the song.
- A long note at the end of a line keeps its color until the singer stops.
- The line with the title and artist above the lyrics is no longer shown as something to sing.
- Lyrics sources that refused to answer are asked again when none of the lyrics that were found fit the recording.

For songs that are already in the library, open the song, choose Reprocess and then "Search lyrics again and time them".

## [0.3.3] - 2026-12-29

### Fixed
- Online rooms: a singer who leaves the stage and opens it again is heard by the others ([#17], [@love306]).
- Online rooms: the backing track no longer jumps every moment on devices whose sound comes out late ([#18], [@love306]).
- Online rooms: the room shows the microphone as off after the singer has left the stage.

## [0.3.2] - 2026-12-28

### Added
- Jellyfin, Navidrome (and other servers with the Subsonic API) and Plex: connect your own music server, search it and import songs, albums and playlists. Plex has not been tried with a real server yet.
- A Docker image, `ghcr.io/owenliu0924/keyup`, for x86-64 and ARM64. NVIDIA graphics cards work with the same image.
- Macs with Apple silicon, macOS 14 and at least 16 GB of memory prepare songs on their GPU, and fall back to the processor when that fails. Tested on a virtual Mac, not yet on a real one.

### Changed
- On those Macs, the recommended preset now means a preset for the GPU, so KeyUp asks to download other models. Choose Fast to stay on the processor.
- The Compose files use the published image. `packaging/docker/Dockerfile.cuda` is gone; add `--gpus all` or `docker-compose.cuda.yml` instead.

### Fixed
- In practice mode, the switch and its label no longer cover the line number and the stop button.
- On the Rooms page, the note about sound no longer touches the heading below it.

## [0.3.1] - 2026-12-28

### Added
- Guides for contributors and maintainers, a security policy, this changelog and a [list of all models](docs/MODELS.md).

### Changed
- Logs, error details, the command line help and the API documentation are in English, and so are all code comments and developer documents.
- The installer is in English when Windows uses a language that KeyUp does not have.
- The code is formatted with rustfmt, Prettier and Ruff. `git config blame.ignoreRevsFile .git-blame-ignore-revs` hides that commit in `git blame`.

## [0.3.0] - 2026-12-28

### Added
- Online rooms where everyone sings the same song at the same time on their own device, with a waiting room, a live ranking, watchers and shared results.
- Invite links that friends open in a browser, a connection check and a hosting guide with pictures.
- Five scenarios (on your own, living room, party, friends far away, server) that remember their settings.
- Skins: rank and judgement pictures, backgrounds, fonts, sounds, colors and CSS, with an editor. See [docs/SKINS.md](docs/SKINS.md).
- Four styles for the song list, and the difficulty number on phones.
- Skip the intro, breaks and outro ([#14], [@Koios1143]).
- Symbols and an optional count for singing techniques ([#16], [@Koios1143]).
- The key you used last time, one tap away ([#15], [@Koios1143]).
- A mark that shows who is being recorded ([#13], [@Koios1143]).

### Changed
- A song that is cut short keeps its score and recordings ([#12], [@Koios1143]).

### Fixed
- In online rooms, only the person who opened the room heard the music.
- Microphones stayed silent after a pause ([#9], [@Koios1143]).
- Some kanji had readings that did not fit the word ([#10], [@Koios1143]).
- The lines of the pitch grid were not evenly spaced ([#11], [@Koios1143]).
- KeyUp could become unreachable after a change of the network settings.

## [0.2.7] - 2026-12-27

### Added
- Lyrics next to the preview, with a play button and a seek bar.
- Previews on phones while somebody else sings.
- Four seconds to get ready when a song starts with its first line.
- An optional start line in the pitch guide.
- A package for Arch Linux, built from source.

### Changed
- Sorting the song list is now a button.

### Fixed
- The lyrics on the remote disappeared for a moment after every action.
- Panels on iPhones only dimmed the page, and messages had no text.
- The page behind an open panel scrolled on phones, and quick taps zoomed the page.
- Backing vocals disappeared from the stage too early.
- The song list lost its position.
- Linux: the video flashed black, and the stage ignored the chosen display.

Most of 0.2.7 was made by [@Koios1143].

## [0.2.6] - 2026-12-27

### Added
- One button to request a song, from the library, YouTube, Bilibili or a link.
- "Keep in library after singing".
- "Choose lyrics" in the queue and on the stage.
- Limits for the length of the queue and for adding playlists.

### Changed
- The queue has its own tab on phones and shows the state and length of every song.
- Simple mode is a setting of the host.
- Only people who may add songs see the import page.

### Fixed
- The remote on phones jumped while the lyrics changed.
- The romaji of Japanese songs follows the romaji that comes with the lyrics.
- The language of a song is checked against what is sung.
- Simple mode could use the lyrics of a different song.
- Bilibili links with a language in the address could not be opened.

## [0.2.5] - 2026-12-26

### Added
- Play only the notes in the song editor (`P`).
- "Listen" on the result screen, and a mark on songs that have a recording.

### Fixed
- KeyUp explains why the music of a recording cannot be loaded, and lets you try again.
- A long note in the song editor kept sounding after a pause.

## [0.2.4] - 2026-12-26

### Changed
- "Check" in the song editor now says "Timing unsure" and can be confirmed.

### Fixed
- Songs from Bilibili failed with an older yt-dlp. KeyUp now updates its own copy when a site refuses a download.

## [0.2.3] - 2026-12-26

### Added
- Single room: everyone uses the room of the host.
- A spinner while KeyUp searches YouTube and Bilibili.

### Fixed
- Previews from another room still played on the host.
- Previews on a phone stop while its microphone is on.

## [0.2.2] - 2026-12-26

### Added
- Better video export: clips, fades, square format, own background and cover image, in the background.
- Automatic alignment of recordings.
- Sing on your own device when you open somebody else's KeyUp from outside.
- KeyUp asks about updates when it starts.
- A guide vocal level per person or for the whole stage.
- The owner can set a PIN for a member who forgot it.

### Fixed
- A song that was started before it was ready stayed at 0 points.
- Previews played on top of each other and on top of the song.
- There was no pause button in another room.
- Parts of the melody without lyrics were scored.
- Exported videos had slightly wrong colors in some players.

## [0.2.1] - 2026-12-25

### Fixed
- Accounts can be created from outside the network, with the room code and a PIN.
- KeyUp hears the language of a song again when Qwen3-ASR is the only speech model.

## [0.2.0] - 2026-12-25

### Added
- Relay: two to eight people take turns in one song.
- Animated reactions from phones.
- Recording for each song, listening on the result page, and video export.
- Lyrics timing and a pitch guide for each singer of a duet, with an optional model.
- Search on YouTube and Bilibili from the song page.
- A maximum song length.
- Up to eight computers can process new songs at the same time.
- Return to the stage automatically.

### Changed
- KeyUp listens to the singer to choose between Japanese readings.

### Fixed
- Deleting your recording deleted those of the people you sang with.
- Recordings drifted after a part was skipped or repeated.
- The pinyin of 重 in words such as 重來, and Japanese words in old spelling.

## [0.1.4] - 2026-12-25

### Fixed
- Singing in an online room from outside was not scored.
- External links in the Windows app open with a normal click.
- PINs have at least 6 digits everywhere.
- Failed latency calibration explains what to do.

## [0.1.3] - 2026-12-25

The first public release.

[Unreleased]: https://github.com/owenliu0924/KeyUp/compare/v0.3.7...HEAD
[0.3.7]: https://github.com/owenliu0924/KeyUp/compare/v0.3.6...v0.3.7
[0.3.6]: https://github.com/owenliu0924/KeyUp/compare/v0.3.5...v0.3.6
[0.3.5]: https://github.com/owenliu0924/KeyUp/compare/v0.3.4...v0.3.5
[0.3.4]: https://github.com/owenliu0924/KeyUp/compare/v0.3.3...v0.3.4
[0.3.3]: https://github.com/owenliu0924/KeyUp/compare/v0.3.2...v0.3.3
[0.3.2]: https://github.com/owenliu0924/KeyUp/compare/v0.3.1...v0.3.2
[0.3.1]: https://github.com/owenliu0924/KeyUp/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/owenliu0924/KeyUp/compare/v0.2.7...v0.3.0
[0.2.7]: https://github.com/owenliu0924/KeyUp/compare/v0.2.6...v0.2.7
[0.2.6]: https://github.com/owenliu0924/KeyUp/compare/v0.2.5...v0.2.6
[0.2.5]: https://github.com/owenliu0924/KeyUp/compare/v0.2.4...v0.2.5
[0.2.4]: https://github.com/owenliu0924/KeyUp/compare/v0.2.3...v0.2.4
[0.2.3]: https://github.com/owenliu0924/KeyUp/compare/v0.2.2...v0.2.3
[0.2.2]: https://github.com/owenliu0924/KeyUp/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/owenliu0924/KeyUp/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/owenliu0924/KeyUp/compare/v0.1.4...v0.2.0
[0.1.4]: https://github.com/owenliu0924/KeyUp/compare/v0.1.3...v0.1.4
[0.1.3]: https://github.com/owenliu0924/KeyUp/releases/tag/v0.1.3
[#9]: https://github.com/owenliu0924/KeyUp/pull/9
[#10]: https://github.com/owenliu0924/KeyUp/pull/10
[#11]: https://github.com/owenliu0924/KeyUp/pull/11
[#12]: https://github.com/owenliu0924/KeyUp/pull/12
[#13]: https://github.com/owenliu0924/KeyUp/pull/13
[#14]: https://github.com/owenliu0924/KeyUp/pull/14
[#15]: https://github.com/owenliu0924/KeyUp/pull/15
[#16]: https://github.com/owenliu0924/KeyUp/pull/16
[#17]: https://github.com/owenliu0924/KeyUp/issues/17
[#18]: https://github.com/owenliu0924/KeyUp/issues/18
[#19]: https://github.com/owenliu0924/KeyUp/pull/19
[#20]: https://github.com/owenliu0924/KeyUp/pull/20
[#21]: https://github.com/owenliu0924/KeyUp/pull/21
[#23]: https://github.com/owenliu0924/KeyUp/pull/23
[#24]: https://github.com/owenliu0924/KeyUp/issues/24
[#25]: https://github.com/owenliu0924/KeyUp/issues/25
[#26]: https://github.com/owenliu0924/KeyUp/pull/26
[#27]: https://github.com/owenliu0924/KeyUp/pull/27
[#28]: https://github.com/owenliu0924/KeyUp/issues/28
[@Koios1143]: https://github.com/Koios1143
[@love306]: https://github.com/love306
[@torridfish]: https://github.com/torridfish
