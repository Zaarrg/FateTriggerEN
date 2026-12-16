# Fate Trigger EN

<p align="center">
  <img src="docs/screenshots/lobby-battle-royale.webp" width="49%" alt="Battle royale lobby in English">
  <img src="docs/screenshots/lobby-extraction.webp" width="49%" alt="Extraction lobby in English">
</p>
<p align="center">
  <img src="docs/screenshots/inventory.webp" width="49%" alt="Inventory in English">
  <img src="docs/screenshots/draw.webp" width="49%" alt="Draw screen in English">
</p>

Desktop app (Rust, gpui) that makes the Chinese **WeGame** version of Fate Trigger playable in English:

- switches the in-game text language to English (`localstorage.json`, with a backup first)
- installs a small override pak with the English text the game is missing
- optionally raises the lobby/menu frame-rate cap

Game files are never modified. The patch is one extra file, `S1Game\Content\Paks\FateTriggerEN-Windows_P.pak`;
**Remove patch** deletes it. Every key the app needs is found in the game exe on each run, so it keeps working
after game updates.

## Usage

Download `FateTriggerEN-v<version>.zip` from the releases and unzip it anywhere (keep `base.json` next to the exe).

1. Close the game. Start `FateTriggerEN.exe`. The WeGame install folder is found automatically (running game, the
   folders around the exe, WeGame folders on every drive). If it is not found, click **Browse…** and pick the folder
   that contains `S1Game`.
2. Optional: set **Lobby FPS** (e.g. 144; 0 keeps the game default).
3. Click **Install English**. After a game update, click it again.

The app refuses to change anything while the game is running.

### Files

Everything works offline. The app keeps its files next to the exe:

| File | Purpose |
|---|---|
| `base.json` | Shipped translations (Chinese text -> English) |
| `user.json` | Your own translations; win over `base.json` |
| `new.json` | Written by **Export new.json**: texts no file translates yet, with empty values to fill in |
| `settings.json` | Game folder, lobby FPS, update URL |
| `backups\` | Save file backups |

### New texts after a game update

1. **Scan game** shows how much text is covered.
2. **Export new.json**, fill in the English values (any editor, or an AI).
3. **Merge new.json** moves the filled entries into `user.json`, then **Install English** again.

### Translation updates (optional)

Set **Translation update URL** to a raw `base.json` (e.g. on GitHub). **Check for update** downloads it when its
`revision` is higher than the local one. Leave it empty to stay offline.

## How it works

- **Save key**: 32-char UTF-16 string in `S1Game-Win64-Shipping.exe`; the save (`AES-256-ECB`, hex, double PKCS7)
  is edited only at `PDCCCurTxtLanguage`.
- **Pak key**: 44-char base64 string in the exe; right when it decrypts a pak index to `../`.
- **Missing text**: the en-US `Game.locres` lacks most current text, because the string tables and DataTables changed
  after the last localization export (some only moved to a new namespace). The app scans all DataTables, blueprints
  and UI widgets for text keys (string tables declare their own namespace, often different from the file name), then
  picks English in this order: `user.json`, official English of the same key in its old
  namespace, official English of the same Chinese text, `base.json`. Untranslated texts go to `new.json`.
- **Changed texts**: about 900 official English entries were made from an older Chinese text. The game checks a hash
  of the source and shows Chinese when it no longer matches, so these are re-translated like missing ones (falling
  back to the old official English rather than Chinese).
- **Patch**: en-US `Game.locres` with the entries added (CityHash64 key hashes, CRC32 source hashes), the same file
  as `en` for other English Windows locales, the zh-Hans `Game.locres` with English in place of Chinese (some screens
  look text up in the native culture), and `WindowsEngine.ini` starting the game in en-US, plus
  `r.UserSettings.Lobby.MaxFPS` under `[ConsoleVariables]` when a lobby FPS is set.
  Written as an unsigned `_P` pak (version and compression names copied from the game), which loads after the
  base paks.

## Build

Requires a recent stable Rust (gpui needs newer than 1.92; built with 1.100).

```
cargo build --release
```

Output: `target\release\fate-trigger-en.exe`. While running from `target\`, the app uses the project folder for its
files (so `base.json` here is used).

### Release

```
.\release.ps1
```

Builds the release exe and writes `dist\FateTriggerEN-v<version>.zip` (`FateTriggerEN.exe` + `base.json`), with the
version from `Cargo.toml`. `dist\` is not tracked; upload the zip to the GitHub release.

`cargo test --release` with `FT_GAME` set to the install folder checks the formats against a real install
(LocRes round trip and hashes, pak write/read, analysis).

## Source

| Path | Contents |
|---|---|
| `src/formats/` | AES, FString reader, LocRes, hashes, pak read/write |
| `src/game/` | Install detection, key search, pak access, save file |
| `src/translation/` | Asset text scan, translation files, English resolution |
| `src/patch.rs` | Building, installing and removing the override pak |
| `src/settings.rs` | Settings and the app folder |
| `src/ui/` | gpui window, actions, background jobs |
| `base.json` | Shipped translations; raise `revision` when publishing a new one |
| `release.ps1` | Release build and zip |

## Contributing translations

`base.json` holds the shipped translations as Chinese source text -> English. To fix or improve a translation, open a
pull request that changes the entry in `base.json` (leave `revision` alone: it is raised when a new `base.json` is
published, which is how the app's update check sees it). Keep `{0}`-style placeholders,
`<span ...>…</>` tags and line breaks exactly as in the Chinese text, and keep UI labels about as short as the
original so layouts do not break.

For local fixes without a pull request, put the same entries in `user.json` next to the exe: they win over
`base.json`. **Export new.json** lists texts no file translates yet; good additions there are welcome as pull
requests to `base.json` too.

## Risk

Fate Trigger uses the ACE anti-cheat. The override pak only contains text and an ini, and it loaded fine in testing,
but any change to game content carries some risk. Use at your own discretion.

## AI disclaimer

The English translations in `base.json` were made by AI (Claude) and may contain errors or invented names.
The code and reverse engineering were done with some AI assistance.
