# Languages

Every language is one file. [`en.json`](en.json) has all texts; what another file lacks is shown in English.

## Trying out a translation

1. Copy `en.json` and name it after the language: `fr.json`, or `pt-BR.json` if the country matters. The names are the usual [language tags](https://www.w3.org/International/articles/language-tags/).
2. Put it into the folder `languages` in the data of Glowping: `%LOCALAPPDATA%\app.glowping.desktop\languages` under Windows, `~/.local/share/app.glowping.desktop/languages` under Linux, or `data\languages` next to the portable version. Create the folder if it is missing.
3. Start Glowping and choose the language in the settings.

A file there also replaces an included one, so corrections can be tried out the same way.

## Translating

- `name` is how the language calls itself.
- `linux` replaces texts of `ui` that speak of Windows. Glowping uses them under Linux.
- `format` says how decimals and dates are written.
- Words in braces such as `{host}` are filled in by the program. They have to stay, but may move.
- Texts with `one` and `other` depend on a number. Languages with more forms add `zero`, `two`, `few` or `many`, as listed in the [plural rules](https://www.unicode.org/cldr/charts/latest/supplemental/language_plural_rules.html) of Unicode. Keep `{n}` in every form for which more than one number is possible.
- Keep it short and simple. Glowping is for people who do not know much about networks.

## Passing it on

Open a pull request with the file. For Glowping to include it, it also has to be listed in [`crates/core/src/texts.rs`](../crates/core/src/texts.rs); a test checks that nothing is missing.
