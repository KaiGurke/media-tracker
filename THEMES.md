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
| `glossy`      | no       | `true` makes the navigation buttons and the add (+) button glossy, see [Glossy buttons](#glossy-buttons). Default: `false`. |
| `gloss_style` | no       | The look of the gloss: `"aqua"`, `"glass"`, `"streak"`, `"orb"`, `"vista"` or `"visor"`. Default: `"aqua"`. Only used when `glossy` is `true`. |
| `border_radius` | no     | How round the corners of the navigation buttons, the add button and the entry cards are, from `0` (square) to `50`, see [Border radius](#border-radius). Default: `8`. |
| `button_color` | no      | The fill of buttons (Open, Edit, Delete, Add, Cancel, Choose file and so on), see [Button and dropdown colors](#button-and-dropdown-colors). Default: the `base` style's own. |
| `dropdown_color` | no    | The fill of dropdowns (the Status, Category, Language and Theme pickers). Default: the same as the buttons. |
| `background`  | no       | A picture behind the pages, see [Background pictures](#background-pictures). |
| `page_backgrounds` | no  | Changes to the background for single pages, see [Different pictures per page](#different-pictures-per-page). |
| `cards`       | no       | The background of the entry cards: color, gradient, opacity and blur, see [Entry cards](#entry-cards). Default: a solid card in the `panel` color. |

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

## Glossy buttons

Turn the gloss on with `"glossy": true` and pick a look with `"gloss_style"`:

```json
"glossy": true,
"gloss_style": "aqua"
```

The gloss is a translucent highlight drawn over the button's accent gradient, so it works with any `accent` and `accent_end`. For now the **navigation buttons** and the **add (+) button** can be glossy. (With `glossy` on, the add button is drawn as a gradient button like the navigation buttons; without it, it stays a normal button.) Switch it off again with `"glossy": false`; your `gloss_style` is kept for later.

| Style    | Look |
| -------- | ---- |
| `aqua`   | A bright, rounded highlight over the upper half of the button and a soft glow along the bottom edge, like a drop of water (the classic Mac OS X look). |
| `glass`  | The button is split at its middle: a lighter top half and a darker bottom half with a sharp edge between them, like a pane of glass (Windows Vista and 7). |
| `streak` | Slanted bands of light sweeping across the button, like a reflection. |
| `orb`    | A glass orb: a dark rim with a thin light ring inside it, a glossy cap over the top half whose lower edge curves down in the middle, and a bright glow rising from the bottom (the Windows 7 look). |
| `vista`  | The same dark rim and light ring, with the straight, horizontal split of `glass`: lighter above the line, a little darker below it, and a soft glow at the bottom (the Windows Vista look). |
| `visor`  | The same dark rim and light ring, with a cap that follows the top edge and whose lower edge runs low at both sides and rises in a smooth hump in the middle, like the brim of a visor, plus the glow at the bottom. |

The highlight is a little weaker on buttons that are not selected, hovered or pressed. For the best effect pick an `accent` that is not too light, so the white highlight stands out.

`orb`, `vista` and `visor` are built for round buttons. Combine one of them with a large `border_radius` and the add (+) button becomes a glass orb and the navigation buttons become pills (see the **Aero Orb** example, where you only have to change `gloss_style` to compare the three). On square corners they still work, but the rim and the curves of the highlights are less visible.

All gloss shapes, and the gradient of the buttons and cards themselves, are drawn with soft one-pixel edges, so they are not jagged on any screen scaling.

### The Frutiger Aero example

`examples/themes/frutiger-aero.json` (with its picture `frutiger-aero-bg.jpg`) is a complete light theme in the style of the early 2000s "Frutiger Aero" look: aqua gloss, a sky with soap bubbles and a green hill, dark blue text. Try `"glass"` and `"streak"` in it to compare the looks (and `"orb"` for the glass-orb one). The picture was drawn for this project, so you can use it freely.

## Background pictures

A theme can put a picture behind the pages (Browse, the categories and Settings):

```json
"background": {
  "image": "sky.jpg",
  "blur": 6,
  "dim": 0.4
}
```

| Field   | Required | What it does |
| ------- | -------- | ------------ |
| `image` | yes (for a picture) | The picture file: `.jpg`, `.png` or `.webp`. A plain name is looked up in the themes folder, next to the theme file; you can use a subfolder (`"pictures/sky.jpg"`) or a full path (`"/home/me/sky.jpg"`, `"C:\\Users\\me\\sky.jpg"`, with doubled backslashes on Windows). |
| `blur`  | no       | From `0` (sharp, the default) to `50` (very blurry). Roughly the blur radius in pixels on a 1920 pixel wide picture, so `5` is a soft focus and `20` or more hides all detail. |
| `dim`   | no       | From `0` (picture as it is, the default) to `1` (black). Dimming darkens the picture so text stays readable. |

How it looks:

- The picture is **only behind the pages**. The navigation bar stays in the theme's `panel` color on top of it.
- The picture is sized to the whole window (scaled up evenly until it covers it, centered, the overflow cut off) and the navigation bar simply covers its left part. So the picture does not jump or stretch when the bar is wider or the window is resized.
- Without a picture, or until it has loaded, the page uses the theme's `page` color. Big pictures are loaded in the background, so the app never freezes.
- Keep text readable: a bright picture needs a `dim` of `0.4` to `0.6` for white text (a dark theme), or use `blur` to calm down busy pictures.
- A very large picture is shrunk to at most 2560 pixels on the long side, so there is no point in using bigger files.
- If you replace the picture file, the app notices the new file the next time it reloads the folder.

### Different pictures per page

`page_backgrounds` changes the background of single pages. The page names are `browse`, `movies`, `tv`, `anime`, `manga`, `video_games`, `books`, `comics` and `settings`. A page only changes what you name in it, everything else comes from `background`:

```json
"background": { "image": "sky.jpg", "blur": 3, "dim": 0.4 },
"page_backgrounds": {
  "settings": { "blur": 14, "dim": 0.65 },
  "movies":   { "image": "cinema.jpg" },
  "anime":    { "image": "anime/hero.png", "dim": 0.2 },
  "books":    { "image": "" }
}
```

- `settings` keeps the same picture, but blurs and dims it more so forms are easy to read.
- `movies` shows another picture and keeps the blur and dim of `background`.
- `anime` shows another picture in a subfolder with its own dim.
- `books` has **no** picture: an empty `"image": ""` switches it off for that page.
- All other pages use `background` as it is.

You do not need a `background` at all: a theme with only `page_backgrounds` gives a picture to just those pages. A page entry that names no `image` (such as `{ "dim": 0.3 }`) does nothing when the theme has no default picture.

### The xp example

`examples/themes/` in the project has a complete example, `xp.json`, with its picture `xp-bliss.jpg`. Copy **both** files into your themes folder, press **Reload** and pick **XP**. It is a good starting point: a blue panel, a green accent, a picture slightly blurred and dimmed, and a stronger blur and dim on the Settings page. (The picture is the Windows XP "Bliss" wallpaper, which belongs to Microsoft. Use it privately, and replace it with your own picture before you share the theme.)

## Button and dropdown colors

`button_color` and `dropdown_color` set the fill of the ordinary buttons and of the dropdowns:

```json
"button_color": "#3A78E0",
"dropdown_color": "#2457C2"
```

- **Buttons** are the small buttons in the lists (Open, Edit, Delete), the Add/Save, Cancel and Choose file buttons in the dialog, and the add (+) button when the theme is not glossy.
- **Dropdowns** are the pickers: Status and Category in the dialog, the season picker in a list entry, and Language and Theme in Settings. Without a `dropdown_color` they look like the buttons.
- A button under the pointer is moved a little towards white (or towards black on a light color), and a pressed one a bit more, so they always stand out.
- The **navigation buttons** are not affected. They use the accent gradient (see `accent` and `accent_end`).
- The text on a button keeps your `text` color, so pick fills that it stays readable on: a dark fill for light text, a light fill for dark text.
- Both are optional. Leave them out and the buttons and dropdowns look like they do in the plain Dark or Light theme.
- The colors fade when you switch themes, like the others.

## Border radius

`border_radius` sets how round the corners are, in points, from `0` to `50`:

```json
"border_radius": 14
```

- It applies to the **navigation buttons**, the **add (+) button** and the **entry cards**. The default is `8`.
- `0` gives square corners. A value above half of a button's height makes it a pill: the navigation buttons are about 30 points tall, so anything from `15` up makes them fully round at the ends. The add button is 28 by 28, so from `14` up it is a **circle**. Use `50` if you just want "as round as possible".
- A card is taller, so a large radius there looks very round. Give the cards a radius of their own with `"cards": { "border_radius": 10 }`; without it they follow `border_radius`. With bigger radii the text inside a card gets a little more room, so it stays clear of the corners.
- The corner radius changes gradually when you switch themes, like the colors.
- A decimal number is rounded to a whole one.

## Entry cards

Every entry in the lists sits on a card. By default a card is a solid rectangle in the theme's `panel` color, so it stands out from the (darker) page behind it. The `cards` section changes that:

```json
"cards": {
  "color": "#2A63D8",
  "gradient_end": "#1B46A8",
  "gradient_direction": "vertical",
  "opacity": 0.55,
  "blur": 10
}
```

| Field                | What it does |
| -------------------- | ------------ |
| `color`              | The card color, or the **start** of the gradient. Default: the theme's `panel` color. |
| `gradient_end`       | The **end** of the gradient. Leave it out and the card is one solid color. |
| `gradient_direction` | `"vertical"` (top to bottom, the default), `"horizontal"` (left to right) or `"diagonal"` (top left to bottom right). Only used with `gradient_end`. |
| `opacity`            | From `0` (invisible) to `1` (solid, the default). It applies to both gradient colors, so the page, and its picture, shows through. |
| `blur`               | From `0` (the default) to `50`. Blurs the background picture **behind the card**, on top of the page's own blur, like frosted glass. |
| `border_radius`      | From `0` to `50`: the corner radius of the cards. Default: the theme's `border_radius`, see [Border radius](#border-radius). |

Every field is optional, and a theme without `cards` keeps the solid panel-colored card. Some things to know:

- **Blur needs two things:** a card that is not solid (`opacity` below `1`) and a background picture on that page. A solid card hides what is behind it, and without a picture there is nothing to blur. In those cases `blur` simply does nothing.
- **The blur is added to the page's blur.** With a page `blur` of `3` and a card `blur` of `10` the picture behind the cards is blurred as if it had `13`. The page's `dim` applies to it as well, so a card looks like a window onto the same picture.
- **Whole numbers:** `blur` is rounded to a whole number, and `opacity` to 1/255.
- **Keep text readable:** with a low `opacity` the text sits on the picture. Check a bright and a dark spot of your picture, or raise the page's `dim` or the card's `opacity`. In a dark theme, bright pictures need an `opacity` of about `0.5` or more for white text.
- **Loading:** the blurrier copy of the picture is made in the background, like the page picture, and fetched ahead of time for all pages. Until it is ready the card shows its color over the page picture, and then the blurred picture fades in with the page.
- **Switching themes:** card colors and opacity change gradually along with the rest of the theme. The blur and the gradient direction cannot be blended, so they switch halfway.

The **xp** and **Frutiger Aero** examples both use frosted cards (a blue and a white glass gradient at about 55% opacity). The shipped Midnight and Forest themes have opaque gradient cards, which cost nothing to draw.

## Switching themes and loading

- **Smooth switching:** when you pick another theme, the colors change gradually over about a third of a second instead of jumping. The glossy highlight fades in or out (or, between two different styles, the old one fades out before the new one fades in), and background pictures crossfade. The same crossfade happens when you go to a page that has a different picture. Choosing the theme that is already on screen does nothing.
- **Pictures load in the background:** the app never freezes while a picture loads. Until it is there the old picture (or the page color) stays, and then the new one fades in. The pictures of the theme's other pages are fetched right after you pick the theme, so they are usually ready before you open those pages. A picture file that is used with several blur values is only decoded once.
- **Cheap reloads:** the themes folder is checked when the app starts, when you open Settings, when you come back to the app window and when you press **Reload**. Theme files are only read again if their size or modification time changed, so even a folder with hundreds of themes takes a couple of milliseconds to check. Pictures are checked every time, so a replaced picture is picked up without touching the theme file.
- **Big pictures:** a picture is shrunk to at most 2560 pixels on the long side, and a blurred picture is processed at a smaller size, so a very large file does not make the app slower or use more memory. Pictures of about 1920 by 1200 pixels (like the examples) are the sweet spot.

## The file name

The file name (without `.json`) is how the app remembers your choice, so:

- renaming a theme file makes the app forget it was selected, and it falls back to the System theme until you pick it again;
- two files can have the same `name`; they will both be listed;
- only files ending in `.json` are read. Other files and folders are ignored, so you can keep notes or backups with another extension, for example `sunset.json.bak`.

## When something is wrong

If a theme file has a mistake, the app does not crash. The theme is left out of the list and **Settings → Theme** shows the file name and what is wrong with it, for example:

```text
sunset.json: background: blur must be a number from 0 to 50, not 80
sunset.json: page_backgrounds: unknown page "homepage", expected one of browse, movies, tv, ...
sunset.json: "orange" is not a color, use the form #RRGGBB (for example #1E90FF)
sunset.json: missing field `accent` at line 9 column 1
sunset.json: unknown field `acent_end`, expected one of `name`, `author`, ...
```

A picture that cannot be found or read does not stop the theme from loading. The theme works without it, and **Settings → Theme** lists the picture under "These background images could not be used", for example `sunset.json: image "sky.jpg" not found` or `sky.jpg: The image format could not be determined`.

The usual causes are a missing comma between two lines, a missing or extra quote or brace, a color without quotes, a misspelled field name (field names are checked, so a typo is reported instead of being ignored) and a missing required field. The line and column point at the problem. If you cannot find it, a JSON checker such as an editor's built-in one helps.

If you are using a theme and its file is deleted or broken, the app follows the System theme until the file works again.

## Upgrading from older versions

Earlier versions had color pickers and a "Custom" theme stored inside the settings file. On first start of this version your colors are saved as `custom.json` in the themes folder and selected, so nothing changes visually. Midnight and Forest are now regular theme files. The color pickers in Settings are gone; edit the `.json` file instead.
