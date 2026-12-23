# Raspberry X Launcher guide

[Home](../README.md) › Guide

- [Install](#install)
- [Find your games](#find-your-games)
- [Profiles](#profiles)
- [Collections](#collections)
- [Quick menu](#quick-menu)
- [Controller](#controller)
- [Power plan while playing](#power-plan-while-playing)
- [Settings worth knowing](#settings-worth-knowing)
- [Move or export your data](#move-or-export-your-data)
- [Fix a problem](#fix-a-problem)
- [Report a bug](#report-a-bug)

## Install

1. Download the file ending in `x64-setup.exe` from the [latest release](https://github.com/mih7ael/raspberry-x-launcher/releases/latest).
2. Open it. No administrator rights are needed.
3. If Windows shows **"Windows protected your PC"**, click **More info**, then **Run anyway**. The installers are not signed.

To update, download the new installer and run it. The launcher tells you when a new version is out. It does not install it by itself.

## Find your games

Choose **Scan for games**. The launcher also scans each time it starts.

- **Choose the stores:** **Settings > Game detection > Platforms**.
- **Games without a store:** add a folder under **Extra game folders**. Each sub-folder with a game program is added.
- **One game:** choose **Add game** in **My Games** and pick its `.exe`.
- **Xbox and Microsoft Store games** are found when they are installed in an Xbox games folder.

**Remove from library** does not uninstall the game. A scan adds it again if it is still installed. Use **Hide** if you only want it out of the way.

## Profiles

A profile says what starts together. There are two types:

- **Game + apps:** starts a game with your apps and launch options.
- **Apps only:** starts apps without a game.

1. Open **Profiles** and choose **New profile**.
2. Pick the type and add apps. **Common apps** finds apps such as Discord and OBS on your PC. **Running apps** lets you pick one that is open now.
3. For **Game + apps**, choose the games.
4. Save.

Apps start from top to bottom. An app that is already running is not started twice.

To close the apps after the game, turn on **Close apps when the game exits**. It is off for a new profile. It also closes apps from the profile that were already open. Mark an app **Keep this app open** to leave it running.

A game can have several profiles. A profile can also be picked automatically when you press **Play**: on certain days and times, or while an apps-only profile is running.

For a desktop shortcut, open the menu of a game or an apps-only profile and choose **Add desktop shortcut**.

Extra launch arguments and environment variables work only when the game starts from its `.exe`. Games started through a store ignore them.

## Collections

Open **My Games** and use **+** next to **Collections**.

- **Collection:** drag games onto it in the sidebar. It can hold other collections, like folders.
- **Smart collection:** set rules, such as platform, favorite or play time. It fills itself.

Deleting a collection does not delete your games.

## Quick menu

Press <kbd>Ctrl</kbd> + <kbd>Space</kbd> anywhere in Windows. The launcher must be running, in the tray or open.

| Key | Action |
| --- | --- |
| Type | Search games and apps-only profiles |
| <kbd>↑</kbd> <kbd>↓</kbd> | Move |
| <kbd>Enter</kbd> | Start the game or profile. For a running one, stop it |
| <kbd>Ctrl</kbd> + <kbd>P</kbd> | Next profile for the selected game |
| <kbd>Esc</kbd> | Close |

To close a running game you confirm once more.

Other programs cannot use the shortcut while it is on. Change it or turn it off under **Settings > Quick menu**.

## Controller

Turn on **Settings > Controller > Controller mode**. It needs an Xbox-compatible controller and works while the launcher is in front. Press any button to start.

| Button | Action |
| --- | --- |
| D-pad or left stick | Move |
| A | Select |
| B | Back or close |
| Y | Play the selected game |
| X | More actions for the selected game |
| LB / RB | Previous or next page |
| Menu | Search games |

## Power plan while playing

Choose a plan under **Settings > Launching > Power plan while playing**. The default is **Don't change it**.

The plan turns on when a game starts from the launcher. Your old plan comes back when the last game closes. If you change the plan yourself while playing, your choice stays.

## Settings worth knowing

| Setting | Where | What it does |
| --- | --- | --- |
| Start with Windows | General | Opens the launcher when you sign in. Off by default |
| Keep running in the tray when closed | General | On by default. To quit, right-click the tray icon and choose **Exit** |
| Check for updates | General | Asks GitHub once when the launcher starts |
| Download cover art | Game detection | Gets missing covers from Steam, GOG and Epic Games |
| Import playtime from Steam and GOG Galaxy | Game detection | Reads the playtime these stores keep on your PC |
| Wait for game to start | Launching | Raise it if a game takes long to start |
| Close store apps when playing | Launching | Closes the store app of your game. Off by default |

## Move or export your data

**Profiles only:** open **Profiles**, choose **Import or export**, then **Export to file**. On the other PC, choose **Import from file**. Scan for games there first. Imported apps are turned off unless you choose otherwise. The file holds app paths, launch options and notes, so share it with care.

**Everything** (library, playtime, collections, settings). There is no button for this, so you copy the folder by hand:

1. Exit the launcher from the tray icon, on both PCs.
2. Copy the folder `%APPDATA%\com.raspberryx.launcher` to the same place on the other PC. **Settings > About > Open data folder** shows it.
3. Start the launcher and scan for games.

If your Windows user name or drive letters are different, some covers and game paths may not work. Keep a copy of the old folder until everything looks right.

## Fix a problem

**A game is missing.** Check that its store is ticked under **Settings > Game detection**, then scan again. You can also add the game by hand.

**"Started, but not detected".** The launcher did not see the game start. Raise **Wait for game to start**. Playtime is not tracked for that session.

**An app or game did not start.** Open **Launch details** to see each step. If a program moved, choose it again, or scan again.

**A game or app will not close.** Anti-cheat may protect it, or it runs as administrator. Close it from inside the program.

**The quick menu does not open.** Another program may use the shortcut. Choose another one under **Settings > Quick menu**.

**The controller does nothing.** Turn on **Controller mode**, click the launcher and press a button.

**A store game stops when its store app closes.** Set **Close store apps when playing** to **After the game closes**.

## Report a bug

Bugs are only reported on our [Discord](https://discord.gg/DSuF6XgXMG), in **#bug-reports**. One post per bug. Please write:

- What you did and what happened
- The launcher version (**Settings > About**) and your Windows version
- The game and its store
- A picture of the problem, if you have one

For a start problem, open **Launch details** and use **Copy details**. Read the text before you post it, because it can show folder names from your PC.
