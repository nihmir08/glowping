<p align="center">
  <img src="docs/images/banner.png" alt="Glowping – shows where your connection loses packets" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/nihmir08/glowping/releases/latest"><img src="https://img.shields.io/github/v/release/nihmir08/glowping?style=for-the-badge&color=4cc2ff&labelColor=0b0f16&label=release" alt="Latest release" /></a>
  <a href="https://github.com/nihmir08/glowping/releases"><img src="https://img.shields.io/github/downloads/nihmir08/glowping/total?style=for-the-badge&color=4cc2ff&labelColor=0b0f16" alt="Downloads" /></a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-4cc2ff?style=for-the-badge&labelColor=0b0f16" alt="Windows 10 and 11" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-4cc2ff?style=for-the-badge&labelColor=0b0f16" alt="MIT license" /></a>
</p>

<p align="center">
  Lag, dropouts, robot voices? <b>Glowping</b> measures every station between you and a target,<br />
  finds the one where packets get lost, and tells you in plain words who has to fix it.<br />
  Inspired by WinMTR, built from scratch in Rust and Svelte.
</p>

<p align="center">
  <a href="https://github.com/nihmir08/glowping/releases/latest"><img src="https://img.shields.io/badge/Download%20for%20Windows-4cc2ff?style=for-the-badge&logo=windows&logoColor=0b0f16&labelColor=4cc2ff&color=4cc2ff" alt="Download for Windows" height="42" /></a>
</p>

<p align="center">
  <a href="#features">Features</a> ·
  <a href="#install">Install</a> ·
  <a href="#in-the-terminal">Terminal</a> ·
  <a href="#privacy">Privacy</a> ·
  <a href="#make-it-yours">Themes and languages</a> ·
  <a href="#building-from-source">Build</a>
</p>

---

## Features

<table>
  <tr>
    <td width="33%" valign="top"><b>💬 Plain words</b><br />“The problem is in your Wi-Fi” instead of columns of numbers. Harmless loss is recognized as such.</td>
    <td width="33%" valign="top"><b>⚡ Instant</b><br />The whole route appears in a fraction of a second. All stations are measured at the same time, once per second.</td>
    <td width="33%" valign="top"><b>🗂️ Many targets</b><br />Tabs, a board with all targets, and a small window that stays on top of your game.</td>
  </tr>
  <tr>
    <td valign="top"><b>🗺️ World map</b><br />Which cities your packets pass, in which order, and what every leg costs.</td>
    <td valign="top"><b>🔔 Alerts</b><br />Keeps measuring next to the clock and tells you through Windows or Discord when trouble begins and ends.</td>
    <td valign="top"><b>📈 History</b><br />Every measurement is kept, with the minutes in which something was wrong.</td>
  </tr>
  <tr>
    <td valign="top"><b>🌍 A look from outside</b><br />Servers in several countries ping the same target. Is it them or is it you?</td>
    <td valign="top"><b>🏋️ Load test</b><br />Does your ping break down as soon as somebody downloads something?</td>
    <td valign="top"><b>📋 Reports</b><br />Copy a picture, or the classic WinMTR table your provider asks for. Or save HTML, CSV and JSON.</td>
  </tr>
</table>

### The classic table

Everything you know from WinMTR, with the name of each network and a history for every station. Click a station for details.

<p align="center"><img src="docs/images/table.png" alt="Table of all stations, with a verdict above it" width="100%" /></p>

### The route

Your way through the networks: your home, your provider, the exchange, the target. The line changes its color where the loss begins.

<p align="center"><img src="docs/images/route.png" alt="The route through the networks as a line" width="100%" /></p>

### The world map

Numbered stops, arrows for the direction, distances and times for every leg. Places come from the names of the stations wherever possible, and are checked against the speed of light: what cannot be true is not shown.

<p align="center"><img src="docs/images/map.png" alt="The way of the packets on a world map, described step by step" width="100%" /></p>

### All targets at once

<table>
  <tr>
    <td width="68%"><img src="docs/images/board.png" alt="Board with four targets" /></td>
    <td width="32%"><img src="docs/images/mini.png" alt="Small window that stays on top" /></td>
  </tr>
</table>

### More than measuring

<table>
  <tr>
    <td width="50%"><img src="docs/images/outside.png" alt="Servers in other countries ping the same target" /></td>
    <td width="50%"><img src="docs/images/load.png" alt="Load test with the ping while idle, downloading and uploading" /></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/images/history.png" alt="A past measurement with the minutes in which something was wrong" /></td>
    <td width="50%"><img src="docs/images/theme.png" alt="The theme Neon Glass" /></td>
  </tr>
</table>

## Install

1. Download `Glowping_<version>_x64-setup.exe` from the [latest release](https://github.com/nihmir08/glowping/releases/latest) and run it. No administrator rights needed.
2. Windows may show *“Windows protected your PC”* the first time, because Glowping is not signed with a paid certificate. Click **More info → Run anyway**.

**Portable:** unpack `Glowping_<version>_x64_portable.zip` wherever you like. Everything stays in the folder `data` next to the program.

**Updates:** Glowping looks for a new version at the start and every hour, shows what has changed and installs it when you say so. That works for the portable version as well. Every update is signed and checked before it is used.

Glowping needs the Microsoft WebView2 runtime, which comes with Windows 11 and is present on most Windows 10 systems.

## In the terminal

Switch on **Settings → Command in the terminal**, and `glowping` works in every new one:

```
glowping github.com                         opens the window and starts measuring
glowping github.com --report                measures 20 rounds and prints the table
glowping github.com -r -c 100 -o log.csv    writes a file; also .txt, .json and .html
```

The exit code is 0 if the target answers and 1 if it does not. `glowping --help` lists all options; those of WinMTR are understood as well.

## Privacy

Glowping has no account, no ads and no statistics about you. Your history stays on your computer.

| When | What goes where |
| --- | --- |
| While measuring | Pings to the target, the stations on the way and one well-known server for comparison; names of stations are looked up with your DNS server |
| At the start and every hour | A look at the releases on GitHub. Can be switched off in the settings |
| “Check from outside” | The target goes to [Globalping](https://globalping.io). Glowping says so before it starts |
| Load test | Downloads and uploads random data at Cloudflare |
| “Find more places” on the map | Downloads the data of [DB-IP](https://db-ip.com) once. Everything is looked up on your computer |
| Discord messages | Only if you enter a webhook |

Pictures for sharing leave out your own addresses.

## Make it yours

- **Themes** are single CSS files. Three come along, and [this guide](themes/README.md) shows how to write your own; changes appear while you type.
- **Languages** are single JSON files. English, French, German, Polish, Spanish and Turkish come along, and [this guide](languages/README.md) shows how to add another one without building anything.

## Keyboard

| | |
| --- | --- |
| `Enter` / `F5` | Start / start again |
| `Ctrl`+`T`, `Ctrl`+`W`, `Ctrl`+`Tab` | New tab, close tab, next tab |
| `Ctrl`+`1` … `4` | Table, route, board, map |
| `Ctrl`+`M` | Small window |
| `Ctrl`+`C`, `Ctrl`+`S` | Copy the table, save a report |
| `Ctrl`+`H`, `Ctrl`+`,` | History, settings |

## Building from source

Needs [Node.js](https://nodejs.org) 22 and [Rust](https://rustup.rs) with the Visual Studio build tools.

```
npm install
npm run app          builds target/release/glowping.exe
npm run e2e          tests the real program on a desktop you do not see
cargo test
```

| Folder | What is in it |
| --- | --- |
| `crates/core` | Statistics, verdicts, reports. No Windows, no network |
| `crates/probe` | Pings, names and ports, without administrator rights |
| `crates/data` | Names of networks, places, history |
| `crates/console` | The small `glowping.com` for terminals |
| `src-tauri` | The program around it |
| `src` | The window, in Svelte |

## License

[MIT](LICENSE). Components by others are listed in [THIRD-PARTY-LICENSES.md](THIRD-PARTY-LICENSES.md).

Glowping is not affiliated with WinMTR and contains none of its code.
