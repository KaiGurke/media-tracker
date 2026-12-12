# Media Tracker

A small, fast, offline desktop app for keeping track of everything you watch, read and play — movies, TV shows, anime, manga, video games, books and comics — in one place.

Written in Rust with [egui](https://github.com/emilk/egui) / [eframe](https://github.com/emilk/egui/tree/master/crates/eframe). There is no account, no server and no network access: your list is a single JSON file on your own computer.

## Features

- **Seven categories:** Movies, TV, Anime, Manga, Video Games, Books and Comics, plus a **Browse** page that shows everything at once. The sidebar shows how many items each category holds.
- **Status per entry:** Watching, Completed, Planned, On Hold or Dropped.
- **Ratings (0–10)** for completed entries.
- **Season and episode tracking** for TV and Anime: define how many seasons a show has and how many episodes each season has, then update "Watched up to: Season X, Episode Y" straight from the list. A progress bar shows how many episodes you have watched in total.
- **Tags:** free-form tags (type a tag and press Enter or a comma). Duplicates are ignored regardless of case.
- **NSFW flag** to mark entries.
- **Notes** for anything else you want to remember.
- **Search:** a search bar filters the current page by title, notes, tags and status.
- **Automatic saving:** every change is written to disk immediately. Nothing to click, nothing to forget.
- **Safe storage:** writes are atomic (temp file + rename), and a damaged save file is moved aside instead of being overwritten (see [Your data](#your-data)).
- Light and dark theme follow your system.

## Using the app

1. **Add something:** click the **+** button next to the search bar. The dialog starts on the category of the page you are on.
2. **Fill in the dialog:**
   - *Title*, *Status* and *Category* are the basics.
   - For **TV** and **Anime**, set the number of **Seasons** and the **Episodes per season**.
   - The **Rating** slider appears once the status is *Completed*. Ratings are dropped for any other status.
   - Add **Tags**, toggle **NSFW**, and write optional **Notes**.
3. **Track progress:** for TV and Anime entries with seasons set up, use the *Watched up to* controls in the list. Pick a season, then drag or type the episode number. Switching to another season starts that season at episode 0.
4. **Edit or delete:** use the **Edit** and **Delete** buttons on the right of each entry.
5. **Find things:** type in the search bar. It searches the current page only (use **Browse** to search everything).

The **Settings** page currently shows where your data file is stored. More settings are planned.

## Your data

All entries live in a single human-readable JSON file:

| OS      | Location                                                       |
| ------- | -------------------------------------------------------------- |
| Linux   | `~/.local/share/media-tracker/entries.json`                    |
| macOS   | `~/Library/Application Support/media-tracker/entries.json`     |
| Windows | `%APPDATA%\media-tracker\entries.json`                         |

(The exact path is also shown on the in-app **Settings** page. If the platform data directory cannot be determined, the app falls back to `entries.json` in the current directory.)

To **back up** or **move** your list, copy that file.

How the app protects your data:

- **Atomic saves:** data is written to `entries.json.tmp` first and then renamed into place, so a crash mid-save cannot leave a half-written file.
- **Corrupt file:** if `entries.json` cannot be parsed, it is renamed to `entries.corrupt-<unix timestamp>.json`, the app starts with an empty list and shows a dismissable warning with the backup's path.
- **Unreadable or newer file:** if the file cannot be read, or was written by a newer version of the app, saving is disabled for the session so the existing data is never overwritten. A warning banner explains why.
- **Format versioning:** the file stores a `version` field. Older files that lack newer fields (tags, NSFW, seasons, progress) still load.

Example file:

```json
{
  "version": 1,
  "entries": [
    {
      "title": "Cowboy Bebop",
      "media_type": "Anime",
      "status": "Completed",
      "rating": 10,
      "notes": "See you, space cowboy",
      "tags": ["space", "jazz"],
      "nsfw": false,
      "season_episodes": [12, 13],
      "progress": { "season": 2, "episode": 5 }
    }
  ]
}
```

## Installation

There are no prebuilt releases yet, so you build it from source. It is a single `cargo build`.

### Prerequisites

- **Rust 1.95 or newer.** The project uses Rust edition 2024, and the egui/eframe 0.38 dependencies require 1.95. Install via [rustup](https://rustup.rs/), or run `rustup update` if you already have it:
  ```sh
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
  ```
- **Git**
- A desktop that can open a window with GPU rendering. eframe's default renderer is [wgpu](https://wgpu.rs/), which uses Vulkan, Metal or DirectX 12 depending on your OS. Most desktops already satisfy this.
- **Linux only:** a working graphics driver (Mesa/Vulkan) and an X11 or Wayland session. On a minimal install you may also need your distribution's Vulkan and windowing runtime libraries (for example `libvulkan1`, `mesa-vulkan-drivers`, `libxkbcommon` and `libwayland-client` on Debian/Ubuntu). If the window does not open, check that `vulkaninfo` runs.

### Build and run

```sh
git clone https://github.com/KaiGurke/media-tracker.git
cd media-tracker

# run it (debug build, quick to compile)
cargo run

# or build an optimized binary and run that
cargo build --release
./target/release/media-tracker        # Windows: target\release\media-tracker.exe
```

The first build downloads and compiles all dependencies and can take a few minutes. Later builds are incremental and fast.

To install it onto your `PATH` so you can launch it as `media-tracker`:

```sh
cargo install --path .
```

> **Windows note:** release builds are compiled as a GUI application, so no console window opens. Debug builds (`cargo run`) keep the console for log output.

## Development

### Project layout

```
media-tracker/
├── Cargo.toml          # dependencies: eframe, serde, serde_json, dirs
└── src/
    ├── main.rs         # entry point: creates the 900x600 window and starts the app
    ├── app.rs          # MediaTrackerApp: state, pages, add/edit dialog, list rendering
    ├── storage.rs      # JSON persistence: load, atomic save, corrupt-file handling
    ├── models/
    │   ├── media.rs    # MediaEntry, MediaType, Status, EpisodeProgress (+ progress logic)
    │   └── view.rs     # View enum: the pages in the sidebar
    └── ui/
        └── nav.rs      # left navigation panel with per-category counts
```

### How it fits together

- `main.rs` starts eframe and hands control to `MediaTrackerApp`.
- `MediaTrackerApp` (in `app.rs`) owns the in-memory `Vec<MediaEntry>`. On startup it calls `storage::load`; after every change (add, edit, delete, and — once the mouse is released — a progress drag) it calls `storage::save`.
- `storage.rs` serializes entries with `serde`/`serde_json` into the versioned file format described above.
- `models/media.rs` holds the data types and the pure logic for episode counting and clamping progress when seasons change, which is where most of the unit tests live.

### Common commands

```sh
cargo run                 # run in debug mode
cargo test                # run the unit tests
cargo clippy              # lint (if clippy is installed: rustup component add clippy)
cargo fmt                 # format (if rustfmt is installed: rustup component add rustfmt)
cargo build --release     # optimized build
```

### Tests

`cargo test` runs the unit tests, which cover:

- storage: save/load round trip, missing file, corrupt-file backup, newer-format rejection and loading of older save files;
- episode math: totals, watched counts across seasons and progress clamping;
- the add/edit dialog logic (ratings only for completed entries, seasons only for TV/Anime, progress kept when editing) and tag parsing;
- sidebar counts and the modal-dialog backdrop layering.

Tests that touch the disk use temporary directories, never your real save file.

### Changing the save format

If you change the on-disk layout in a way older builds cannot read, bump `FORMAT_VERSION` in `src/storage.rs`. New fields that older files lack should be marked `#[serde(default)]` so existing save files keep loading (see the `tags`, `nsfw`, `season_episodes` and `progress` fields in `MediaEntry`).

### Adding a new category

1. Add a variant to `MediaType` in `src/models/media.rs` (and to `as_str`, `all` and `from_view`).
2. Add a matching variant and label to `View` in `src/models/view.rs`.
3. Add it to the category list in `src/ui/nav.rs` and to the `match` in `ui()` in `src/app.rs`.

## Contributing

The Author will not accept any requests. You may clone/fork this repository if you want to keep developing it.

## License

No license has been specified yet. Until one is added, all rights are reserved by the author.
