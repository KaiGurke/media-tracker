# Example themes

Copy the files you want into your themes folder (**Settings → Theme → Open themes folder**) and press **Reload**. See [THEMES.md](../../THEMES.md) for the format.

## xp

Needs **both** files, which have to stay side by side:

- `xp.json`: the theme
- `xp-bliss.jpg`: the background picture it points to

It shows the background options: one picture behind every page, slightly blurred and dimmed, with a stronger blur and dim on the Settings page. The entry cards are blue glass: a gradient at 55% opacity with the picture blurred behind it (`cards`).

The picture is the "Bliss" wallpaper from Windows XP, which is Microsoft's. It is here as a private example; get your own rights sorted before you publish or redistribute it, or point `image` at a picture of your own.

## frutiger-aero

Needs **both** files, side by side:

- `frutiger-aero.json`: the theme
- `frutiger-aero-bg.jpg`: the background picture (sky, soap bubbles and a green hill, drawn for this project, so it is free to use)

It shows the **glossy buttons** option (`"glossy": true` with `"gloss_style": "aqua"`). Change `gloss_style` to `"glass"` or `"streak"` to try the other two looks, or `glossy` to `false` to switch the gloss off. The entry cards are white frosted glass (a gradient at 55% opacity with the picture blurred behind it); try other `opacity` and `blur` values in `cards`.

## aero-orb

A single file, `aero-orb.json`, with no picture. It shows the **orb** gloss (`"gloss_style": "orb"`; change it to `"vista"` or `"visor"` for the other two glass looks) together with `"border_radius": 50`: the navigation buttons are glass pills and the add button is a round glass orb. The entry cards keep a small radius of their own (`"cards": { "border_radius": 10 }`).

## Button and dropdown colors

All three examples set `button_color` and `dropdown_color`: blue buttons and darker blue dropdowns in xp, light aqua buttons and near-white dropdowns in frutiger-aero, and navy ones in aero-orb. Delete the two lines to get the plain buttons back.
