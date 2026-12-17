# Media Tracker

A small, fast, offline desktop app for keeping track of everything you watch, read and play — movies, TV shows, anime, manga, video games, books and comics — in one place.

Written in Rust with [egui](https://github.com/emilk/egui) / [eframe](https://github.com/emilk/egui/tree/master/crates/eframe). There is no account and no server: your list is a single JSON file on your own computer. The only network requests are the optional "Fetch data" lookup for a pasted Game URL.

## Features

- **Seven categories:** Movies, TV, Anime, Manga, Video Games, Books and Comics, plus a **Browse** page that shows everything at once. The sidebar shows how many items each category holds.
- **Lucide icons:** the interface uses the [Lucide](https://lucide.dev) icon set for categories, statuses, buttons and settings. The sidebar has rounded buttons with a vertical accent gradient and a faint highlight along the top edge.
- **Game URL and Fetch data:** for Video Games, paste a store link (Steam, itch.io, Epic, Game Jolt, GOG, EA, …) and click **Fetch data**. The title is filled in and the game's genres are added as tags. Adult genres (such as Sexual Content or Nudity) are not added as tags; they switch the NSFW option on instead. Steam and Epic are read through their store APIs, itch.io from its info panel, and any other site from its page metadata (JSON-LD, Open Graph, keywords). The request runs in the background with a 10 second timeout. Entries with a Game URL get a **Game page** button that opens the store page in your browser.
- **Status per entry:** Watching (Playing for games, Reading for books, comics and manga), Completed, Planned, On Hold or Dropped.
- **Ratings (0–10)** for completed entries.
- **Season and episode tracking** for TV and Anime: define how many seasons a show has and how many episodes each season has, then update "Watched up to: Season X, Episode Y" straight from the list. A progress bar shows how many episodes you have watched in total.
- **Volume and chapter tracking** for Manga, Books and Comics: define how many volumes there are and how many chapters each volume has, then update "Read up to: Volume X, Chapter Y" from the list, with the same total progress bar.
- **Linked files:** attach a file (for example a video) to any entry and open it with your default app using the **Open** button. The file picker starts in the media folder you set in Settings.
- **Three languages:** English, German (Deutsch) and Dutch (Nederlands), switchable at any time in Settings.
- **Themes as JSON files:** follow the system theme, use Dark or Light, or pick a custom theme. Custom themes are small `.json` files in a themes folder (Midnight and Forest are included); **Settings → Theme** has a button that opens the folder. Themes can also set a background picture behind the pages (blurred and dimmed as you like, and a different one per page). Writing your own takes a few lines, see [THEMES.md](THEMES.md). Themes can also make the navigation buttons and the add button glossy, in six different looks (aqua, glass, streak and the glass orbs orb, vista and visor, which have a dark rim and a light ring), `border_radius` sets how round the buttons and cards are, and `button_color` and `dropdown_color` color the buttons and dropdowns. Themes also style the entry cards: a color or gradient, an opacity, and a blur of the picture behind them (frosted glass). Switching themes fades smoothly (colors, gloss and pictures). `examples/themes/` has three examples: **Aero Orb** (orb gloss and round buttons), **xp** (a background picture and blue glass cards) and **Frutiger Aero** (glossy buttons, a background and white glass cards).
- **Tags:** free-form tags (type a tag and press Enter or a comma). Duplicates are ignored regardless of case.
- **NSFW flag** to mark entries.
- **Notes** for anything else you want to remember.
- **Search:** a search bar filters the current page by title, notes, tags and status.
- **Automatic saving:** every change is written to disk immediately. Nothing to click, nothing to forget.
- **Safe storage:** writes are atomic (temp file + rename), and a damaged save file is moved aside instead of being overwritten (see [Your data](#your-data)).

## Using the app

1. **Add something:** click the **+** button next to the search bar. The dialog starts on the category of the page you are on.
2. **Fill in the dialog:**
   - *Title*, *Status* and *Category* are the basics.
   - For **TV** and **Anime**, set the number of **Seasons** and the **Episodes per season**.
   - For **Manga**, **Books** and **Comics**, set the number of **Volumes** and the **Chapters per volume**.
   - The **Rating** slider appears once the status is *Completed*. Ratings are dropped for any other status.
   - Add **Tags**, toggle **NSFW**, and write optional **Notes**.
   - Optionally link a **File**: click **Choose file...** (the picker opens in your media folder) or paste a path. Files inside the media folder are stored relative to it, so you can move your whole library and the links keep working.
3. **Track progress:** for entries with seasons or volumes set up, use the *Watched up to* (TV, Anime) or *Read up to* (Manga, Books, Comics) controls in the list. Pick a season or volume, then drag or type the episode or chapter number. Switching to another season or volume starts it at 0.
4. **Open a linked file:** click **▶ Open** on an entry to open its file with your system's default app. If the file has moved, an error banner shows the path that was tried.
5. **Edit or delete:** use the **Edit** and **Delete** buttons on the right of each entry.
6. **Find things:** type in the search bar. It searches the current page only (use **Browse** to search everything).

### Settings

- **Language:** English, Deutsch or Nederlands. Applies immediately.
- **Theme:** *System* follows your operating system's light/dark setting, *Dark* and *Light* are built in, and every `.json` file in the themes folder is listed as a custom theme (*Midnight* and *Forest* are included). The **Open themes folder** button next to the list opens that folder, and **Reload** (or switching back to the app) picks up new and edited files. To make your own, see [THEMES.md](THEMES.md).
- **Media folder:** the folder where your local media files live (for example your videos). The file picker for entries starts here, and entries that link to a file inside it are stored relative to it.
- The page also shows where your entries and settings files are stored.

## Your data

All entries live in a single human-readable JSON file:

| OS      | Location                                                       |
| ------- | -------------------------------------------------------------- |
| Linux   | `~/.local/share/media-tracker/entries.json`                    |
| macOS   | `~/Library/Application Support/media-tracker/entries.json`     |
| Windows | `%APPDATA%\media-tracker\entries.json`                         |

(The exact path is also shown on the in-app **Settings** page. If the platform data directory cannot be determined, the app falls back to `entries.json` in the current directory.)

Your settings (language, theme, media folder) are stored next to it in `settings.json`, and custom themes in the `themes` folder next to that (see [THEMES.md](THEMES.md)).

To **back up** or **move** your list, copy those files.

How the app protects your data:

- **Atomic saves:** data is written to `entries.json.tmp` first and then renamed into place, so a crash mid-save cannot leave a half-written file.
- **Corrupt file:** if `entries.json` cannot be parsed, it is renamed to `entries.corrupt-<unix timestamp>.json`, the app starts with an empty list and shows a dismissable warning with the backup's path. `settings.json` is handled the same way (`settings.corrupt-<timestamp>.json`, defaults are used).
- **Unreadable or newer file:** if the file cannot be read, or was written by a newer version of the app, saving is disabled for the session so the existing data is never overwritten. A warning banner explains why.
- **Format versioning:** the file stores a `version` field (currently 2). Older files that lack newer fields (tags, NSFW, seasons, progress, volumes, chapters, linked file) still load. Note that once a newer version of the app has saved the file, older builds will refuse to open it rather than lose data.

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
      "progress": { "season": 2, "episode": 5 },
      "volume_chapters": [],
      "chapter_progress": { "volume": 0, "chapter": 0 },
      "file": "Anime/Cowboy Bebop/s02e05.mkv"
    }
  ]
}
```

## Installation

There are no prebuilt releases yet, so you build it from source. It is a single `cargo build`.

### Prerequisites

- **Rust 1.95 or newer.** The project uses Rust edition 2021, and the egui/eframe 0.38 dependencies require 1.95. Install via [rustup](https://rustup.rs/), or run `rustup update` if you already have it:
  ```sh
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
  ```
- **Git**
- A desktop that can open a window with GPU rendering. eframe's default renderer is [wgpu](https://wgpu.rs/), which uses Vulkan, Metal or DirectX 12 depending on your OS. Most desktops already satisfy this.
- **Linux only:** a working graphics driver (Mesa/Vulkan) and an X11 or Wayland session. On a minimal install you may also need your distribution's Vulkan and windowing runtime libraries (for example `libvulkan1`, `mesa-vulkan-drivers`, `libxkbcommon` and `libwayland-client` on Debian/Ubuntu). If the window does not open, check that `vulkaninfo` runs.
  - The **Choose file / Choose folder** dialogs use the XDG desktop portal, so an `xdg-desktop-portal` backend for your desktop (GNOME, KDE, ...) must be running. Standard desktop installs have one.
  - The **Open** button uses `xdg-open`, which is part of `xdg-utils`.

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
├── Cargo.toml          # dependencies: eframe, serde, serde_json, dirs, rfd, open, ureq, lucide-icons, image
├── THEMES.md           # how to write a custom theme
├── examples/themes/    # example themes: xp (background picture, glass cards), frutiger-aero (glossy buttons, glass cards) and aero-orb (orb gloss, round buttons)
├── assets/themes/      # the theme files copied into a new themes folder (midnight.json, forest.json)
└── src/
    ├── main.rs         # entry point: creates the 900x600 window and starts the app
    ├── background.rs   # theme background pictures: load, blur and cache them, draw them behind the pages
    ├── app.rs          # MediaTrackerApp: state, pages, add/edit dialog, list rendering
    ├── game_info.rs    # "Fetch data": title and genres from a store URL (store parsers + generic fallback)
    ├── i18n.rs         # all UI texts in English / German / Dutch
    ├── storage.rs      # JSON persistence (entries + settings): load, atomic save, corrupt-file handling
    ├── themes.rs       # custom themes: the .json format, the themes folder, loading and error reporting
    ├── models/
    │   ├── media.rs    # MediaEntry, MediaType, Status, episode and chapter progress logic
    │   ├── settings.rs # Settings, Language, Theme and ThemeChoice, media-folder path logic
    │   └── view.rs     # View enum: the pages in the sidebar
    └── ui/
        ├── aa.rs       # soft (anti-aliased) edges for meshes: a one pixel fringe that fades out
        ├── card.rs     # entry card backgrounds: color or gradient, opacity, blurred picture behind
        ├── gloss.rs    # glossy button highlights (aqua, glass, streak, orb, vista, visor)
        ├── icons.rs    # Lucide icon font setup, icon helpers, category/status icon mapping
        ├── nav.rs      # left navigation panel: rounded gradient buttons, icons, per-category counts
        ├── settings.rs # the Settings page
        └── theme.rs    # turns a Theme into egui visuals
```

### How it fits together

- `main.rs` starts eframe and hands control to `MediaTrackerApp`.
- `MediaTrackerApp` (in `app.rs`) owns the in-memory `Vec<MediaEntry>` and the `Settings`. On startup it calls `storage::load` and `storage::load_settings`; after every change (add, edit, delete, and — once the mouse is released — a progress drag) it calls `storage::save`. Settings are saved once the pointer is released and no settings text box is being edited, and again when the app exits.
- `storage.rs` serializes entries and settings with `serde`/`serde_json`. Both files are written atomically.
- `models/media.rs` holds the data types and the pure logic for episode and chapter counting and for clamping progress when seasons or volumes change. Episodes and chapters share the same helper functions.
- `i18n.rs` holds every UI text. Each text is one line in the `texts!` table with its English, German and Dutch version, so a missing translation is a compile error. Names of categories, statuses and views, and texts with numbers in them, are small functions in the same file.
- `themes.rs` reads the custom themes: one `.json` file each in the `themes` folder, with readable error messages for broken files. The app reads the folder on startup, when the Settings page opens, when the window regains focus and on **Reload**.
- `background.rs` loads a theme's background pictures (decode, shrink and blur on one worker thread, each file decoded once, the other pages' pictures fetched ahead of time), crossfades between them and draws them behind the pages only. They are laid out over the whole window and clipped to the page area, so they continue behind the navigation bar.
- `ui/aa.rs` gives meshes smooth edges. egui softens its own filled shapes and lines but not meshes, so the gradient buttons, the gloss and the card backgrounds add a fringe one pixel wide that fades to nothing.
- `ui/card.rs` draws the background of every entry card as meshes behind its text: an exact linear gradient with an opacity and, for see-through cards, the page picture blurred a bit more (`Background::blurred_more`, loaded by the same cache as the page picture) with the page's dimming.
- `ui/theme.rs` converts the active `Theme` into egui `Visuals` and applies it. It runs on startup and whenever the theme changes.
- Linked files: `Settings::resolve_file` turns the stored path into a real one (relative paths live in the media folder); the **Open** button calls `open::that_detached` on it. File and folder pickers come from the `rfd` crate.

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

- storage: save/load round trip, missing file, corrupt-file backup, newer-format rejection, loading of version 1 files, and the same for `settings.json`;
- episode and chapter math: totals, watched/read counts across seasons/volumes and progress clamping;
- the add/edit dialog logic (ratings only for completed entries, seasons only for TV/Anime, volumes and chapters only for Manga/Books/Comics, progress kept when editing, linked files) and tag parsing;
- settings logic: the theme choice and converting the theme of older settings files, resolving and storing file paths relative to the media folder;
- translations (every text exists in every language) and a smoke test that renders every page and the dialog in all three languages;
- theme files (format, mistakes, the themes folder and reloading), entry card backgrounds (gradients, opacity, the blurred picture behind, blending between themes), theme application, the Dark/Light accent matching the system theme, sidebar counts and the modal-dialog backdrop layering.

Tests that touch the disk use temporary directories, never your real save files, and no test launches an external program.

### Changing the save format

If you change the on-disk layout in a way older builds cannot read, bump `FORMAT_VERSION` in `src/storage.rs` (it is 2 since volumes, chapters and linked files were added). New fields that older files lack should be marked `#[serde(default)]` so existing save files keep loading (see the `tags`, `volume_chapters` and `file` fields in `MediaEntry`). `Settings` uses `#[serde(default)]` on the whole struct, so new settings need no version bump.

### Adding a new category

1. Add a variant to `MediaType` in `src/models/media.rs` (and to `all`, `from_view` and, if it has episodes or chapters, `has_episodes` / `has_chapters`).
2. Add a matching variant to `View` in `src/models/view.rs`.
3. Add its translated names to `media_type_name` and `view_label` in `src/i18n.rs`.
4. Add it to the category list in `src/ui/nav.rs`.

### Adding an icon

Icons come from the [`lucide-icons`](https://crates.io/crates/lucide-icons) crate (an icon font). Use the helpers in `src/ui/icons.rs`, for example `icons::rich(Icon::Search, 16)` or `icons::with_text(Icon::Save, "Save")`. To change which icon a category or status uses, edit `media_type_icon` / `status_icon` there.

### Adding a language or a text

- **New text:** add one line to the `texts!` table in `src/i18n.rs` with all three translations, then use `t(lang, Text::YourText)`.
- **New language:** add a variant to `Language` in `src/models/settings.rs` (and to `all` and `native_name`), extend `index()` in `src/i18n.rs`, change the translation arrays from three to four entries (the `texts!` macro and the `pick(...)` helper), then add the new translation to each `texts!` line. The compiler points at every place that needs it.

## Contributing

Issues and pull requests are welcome. Please run `cargo test` and `cargo clippy` before opening a pull request.

## Acknowledgements

Icons by [Lucide](https://lucide.dev), licensed under the ISC license.

## License

No license has been specified yet. Until one is added, all rights are reserved by the author.
