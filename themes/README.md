# Themes

A theme is a single CSS file. In Glowping, open **Settings → Theme → Open folder** and put the file there; it appears in the list with the name from its first comment. While a theme is in use, every saved change appears at once.

The themes in this folder come with Glowping and are meant as examples:

| File | What it shows |
| --- | --- |
| [`midnight.css`](midnight.css) | Six lines are enough for a theme |
| [`neon-glass.css`](neon-glass.css) | All colors, gradients and a bit of glow |
| [`retro.css`](retro.css) | Different shapes, not only colors |
| [`template.css`](template.css) | Every variable with its default, to start from |

## The header

```css
/* name: My theme
 * mode: dark
 */
```

- `name` is shown in the list. Without it, the name of the file is used.
- `mode` is `dark` or `light` if the theme only fits one of them. Leave it out if it works with both.

## Variables

These names stay the same in future versions. Colors not mentioned keep the values of Windows.

| Variable | What it changes |
| --- | --- |
| `--font` | Font of all texts |
| `--font-display` | Font of large headings |
| `--font-icons` | Font with the icons |
| `--font-size` | Size of normal text |
| `--font-size-small` | Size of explanations |
| `--radius-control` | Rounding of buttons and fields |
| `--radius-card` | Rounding of areas |
| `--radius-flyout` | Rounding of menus and dialogs |
| `--radius-window` | Rounding of the window itself. Only under Linux; Windows takes care of it itself |
| `--space` | Distance between buttons |
| `--page-padding` | Distance to the edge of the window |
| `--titlebar-height` | Height of the title bar |
| `--row-height` | Height of a row in the table |
| `--ease` | Course of animations |
| `--accent` | Main buttons, switches, highlights |
| `--on-accent` | Text on the accent color |
| `--window` | Behind everything; may be a gradient. `transparent` shows the background of Windows 11 |
| `--window-solid` | The same where nothing may shine through |
| `--card` | Areas |
| `--card-hover` | Areas under the mouse |
| `--card-border` | Edge of areas |
| `--control` | Buttons |
| `--control-hover` | Buttons under the mouse |
| `--control-border` | Edge of buttons and fields |
| `--control-border-top` | Upper edge of buttons |
| `--control-border-bottom` | Lower edge of buttons |
| `--field` | Text fields |
| `--field-focus` | Text field with the cursor |
| `--field-underline` | Lower edge of text fields |
| `--subtle` | Rows and quiet buttons under the mouse |
| `--subtle-pressed` | The same while pressed |
| `--divider` | Dividing lines |
| `--flyout` | Menus and dialogs |
| `--flyout-border` | Edge of menus and dialogs |
| `--shadow` | Shadows |
| `--text` | Text |
| `--text-secondary` | Explanations |
| `--text-tertiary` | Least important text |
| `--good` | Everything is fine |
| `--warn` | Warning |
| `--bad` | Trouble |
| `--on-bad` | Text on the color of trouble |
| `--warn-background` | Behind warnings |
| `--bad-background` | Behind trouble |
| `--chart-line` | Response times in charts |
| `--chart-loss` | Lost packets in charts |
| `--map-sea` | Sea on the map |
| `--map-land` | Land on the map |
| `--map-border` | Borders on the map |
| `--map-text` | Names of countries on the map |
| `--close-hover` | Close button under the mouse |

## Beyond variables

Any CSS works, and simple selectors are enough: all rules of Glowping itself lie in a [cascade layer](https://developer.mozilla.org/docs/Web/CSS/@layer), so the rules of a theme always win. Useful classes are `.card`, `.button`, `.button.primary`, `.field`, `.input`, `.info` (the verdict), `.tab`, `.flyout`, `.line` (a row of the table), `.hop` (a station of the route) and `.dot`. Unlike the variables, they may change with new versions.

Themes cannot load anything from the internet. Pictures and fonts have to be embedded as `data:` addresses.

Lines like `mode: dark` outside the comment are a common mistake, also of AIs: a browser drops everything that follows. Glowping repairs that by itself.

If a theme makes Glowping unusable, start it with `glowping --no-theme` and choose another one.
