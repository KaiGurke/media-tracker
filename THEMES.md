# Making your own themes

Media Tracker themes are small text files. Each theme is one `.json` file in the **themes folder**. Add a file and the theme shows up in **Settings → Theme**. There is nothing to compile and no restart needed.

## Where the themes folder is

In **Settings → Theme**, click **Open themes folder**. The folder is also shown at the bottom of the Settings page, under *Data*. By default it sits next to your saved list and settings:

| System  | Folder                                              |
| ------- | --------------------------------------------------- |
| Linux   | `~/.local/share/media-tracker/themes`               |
| macOS   | `~/Library/Application Support/media-tracker/themes` |
| Windows | `%APPDATA%\media-tracker\themes`                    |

The first time the app starts it creates the folder and puts two example themes in it, **Midnight** and **Forest**. After that the folder is yours: edit them, copy them or delete them. A deleted theme is not brought back. (Dark, Light and System are built in and are not files.)

## Quick start

1. Click **Open themes folder**.
2. Copy `midnight.json` and rename the copy, for example `sunset.json`.
3. Open `sunset.json` in any text editor and change the colors.
4. Back in the app, click **Reload** (or just switch back to the app window, which reloads by itself) and pick your theme from the list.

If you edit the theme you are currently using, the new colors are applied as soon as the app reloads the folder.

## The file format

A complete theme:

```json
{
  "name": "Sunset",
  "author": "Your Name",
  "description": "Warm dark theme with an orange-to-pink accent.",
  "base": "dark",
  "panel": "#241418",
  "page": "#170C0F",
  "text": "#F4E3DC",
  "accent": "#FF8C42",
  "accent_end": "#E8467C"
}
```

| Field         | Required | What it does |
| ------------- | -------- | ------------ |
| `panel`       | yes      | Background of the navigation bar, dialogs and other panels. |
| `page`        | yes      | Background of the main page behind your lists. |
| `text`        | yes      | Color of all text. |
| `accent`      | yes      | The highlight color: the **top** of the navigation buttons' gradient, selected text, links and the selected item in lists. |
| `accent_end`  | no       | The **bottom** of the navigation buttons' gradient. Leave it out and the accent is one solid color. |
| `base`        | no       | `"dark"` or `"light"`. Decides the look of everything you do not color yourself (buttons, sliders, input boxes, scrollbars). Default: `"dark"`. |
| `name`        | no       | The name shown in the theme list. Default: the file name without `.json`. |
| `author`      | no       | Free text. The app ignores it. |
| `description` | no       | Free text. The app ignores it. |

### Colors

Colors are written as text in quotes, in hexadecimal:

- `"#RRGGBB"`, for example `"#FF8C42"` (orange)
- `"#RGB"`, a short form where every digit is doubled: `"#F80"` means `"#FF8800"`
- the `#` is optional and upper or lower case both work

You can pick colors with any color picker (search the web for "hex color picker") and paste the code.

### Tips for good-looking themes

- Make `page` a little **darker** than `panel` in a dark theme (a little lighter in a light theme), so the navigation bar stands out from the page.
- Keep `text` clearly different from both backgrounds so it stays readable.
- Text on the selected navigation button switches between black and white by itself, so any `accent` color is readable.
- For a gradient, choose two related hues, for example blue → violet. `accent` is at the top of each button and `accent_end` at the bottom.
- Set `base` to `"light"` for any theme with light backgrounds. Otherwise widgets such as input boxes and buttons are drawn for dark backgrounds.

## The file name

The file name (without `.json`) is how the app remembers your choice, so:

- renaming a theme file makes the app forget it was selected, and it falls back to the System theme until you pick it again;
- two files can have the same `name`; they will both be listed;
- only files ending in `.json` are read. Other files and folders are ignored, so you can keep notes or backups with another extension, for example `sunset.json.bak`.

## When something is wrong

If a theme file has a mistake, the app does not crash. The theme is left out of the list and **Settings → Theme** shows the file name and what is wrong with it, for example:

```text
sunset.json: "orange" is not a color, use the form #RRGGBB (for example #1E90FF)
sunset.json: missing field `accent` at line 9 column 1
sunset.json: unknown field `acent_end`, expected one of `name`, `author`, ...
```

The usual causes are a missing comma between two lines, a missing or extra quote or brace, a color without quotes, a misspelled field name (field names are checked, so a typo is reported instead of being ignored) and a missing required field. The line and column point at the problem. If you cannot find it, a JSON checker such as an editor's built-in one helps.

If you are using a theme and its file is deleted or broken, the app follows the System theme until the file works again.

## Upgrading from older versions

Earlier versions had color pickers and a "Custom" theme stored inside the settings file. On first start of this version your colors are saved as `custom.json` in the themes folder and selected, so nothing changes visually. Midnight and Forest are now regular theme files. The color pickers in Settings are gone; edit the `.json` file instead.
