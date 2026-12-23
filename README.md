<h1 align="center">
  <img src="docs/banner.webp" alt="Raspberry X Launcher: lightweight, optimized, fast" width="830">
</h1>

<p align="center">
  <a href="https://discord.gg/DSuF6XgXMG"><img alt="Discord: join" src="https://img.shields.io/badge/Discord-Join-E3114B?style=for-the-badge&logo=discord&logoColor=white"></a>
  <a href="docs/README.md"><img alt="Documentation: read" src="https://img.shields.io/badge/Documentation-Read-E3114B?style=for-the-badge&logo=readthedocs&logoColor=white"></a>
  <a href="https://github.com/mih7ael/raspberry-x-launcher/releases/latest"><img alt="Download the latest version" src="https://img.shields.io/github/v/release/mih7ael/raspberry-x-launcher?style=for-the-badge&label=Download&logo=github&logoColor=white&color=E3114B"></a>
</p>

<p align="center">All your games in one library. One click starts your game and the apps you use with it.</p>

<p align="center">
  <img src="docs/demo.webp" alt="A tour of Raspberry X Launcher: home, library, storage, profiles, activity, settings and the quick menu" width="830">
</p>

## Install

1. Download the file ending in `x64-setup.exe` from the [latest release](https://github.com/mih7ael/raspberry-x-launcher/releases/latest).
2. Open it. It installs for your Windows user only and needs no administrator rights.
3. Open the launcher and choose **Scan for games**.

You need 64-bit Windows 10 or 11. To install for all users, use the `.msi` file. It asks for administrator rights.

> [!NOTE]
> The installers are not signed, so Windows may show **"Windows protected your PC"**. Click **More info**, then **Run anyway**.

## What it does

| Feature | What you get | Read more |
| --- | --- | --- |
| One library | Finds games from Steam, Epic Games, GOG, EA app, Ubisoft Connect, Battle.net, Rockstar, Riot Games, Xbox, Amazon Games and Roblox. Add any other game by hand. | [Find games](docs/README.md#find-your-games) |
| Profiles | Starts a game together with apps such as Discord, OBS or Spotify. It can close them after the game. | [Profiles](docs/README.md#profiles) |
| Collections | Your own groups of games, or smart collections that fill themselves by rules. | [Collections](docs/README.md#collections) |
| Activity | Your play sessions, playtime and most played games. Imports playtime from Steam and GOG Galaxy. | [Settings](docs/README.md#settings-worth-knowing) |
| Quick menu | Press <kbd>Ctrl</kbd> + <kbd>Space</kbd> to search and start a game from anywhere. | [Quick menu](docs/README.md#quick-menu) |
| Controller mode | Use an Xbox-compatible controller in the launcher. | [Controller](docs/README.md#controller) |
| Power plan | Can switch Windows to a power plan you choose while you play, and back after. | [Power plan](docs/README.md#power-plan-while-playing) |
| Shortcuts | Desktop shortcuts for games and for apps-only profiles. | [Profiles](docs/README.md#profiles) |

The launcher follows your Windows language: English, Deutsch, Hrvatski, Français, Español, Русский or Norsk.

## Light by design

- No account, no ads, no telemetry.
- In the tray, the window is unloaded after a short while. The launcher stays ready for the quick menu and playtime.
- Your library stays on your PC. The launcher goes online only for cover art from the game stores, and to ask GitHub once per start for a new version. You can turn both off.

## Raspberry X OS

Want a clean Windows 11 tuned for gaming, with an app for its settings? Look at [Raspberry X OS](https://github.com/mih7ael/raspberry-x-os). You do not need it for the launcher. The launcher works on normal Windows 10 and 11 too.

## Help and bugs

Read the [documentation](docs/README.md) first. For questions, ideas and bugs, join our [Discord](https://discord.gg/DSuF6XgXMG). Bugs are only reported there.

## Build from source

You need [Node.js](https://nodejs.org) and [Rust](https://rustup.rs).

```powershell
npm ci
npx tauri build
```

The installers are in `src-tauri/target/release/bundle/`.

## License

[GPL-3.0](LICENSE). Game names and cover art belong to their owners.
