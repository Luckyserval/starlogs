<div align="center">

**¿Qué idioma prefieres? · Which language do you prefer?**

<a href="README.md"><img src="docs/idioma-es.svg" alt="Español" height="40"></a>&nbsp;&nbsp;<a href="README.en.md"><img src="docs/idioma-en.svg" alt="English" height="40"></a>

</div>

# Starlogs - your roleplay journal

The companion app for *Warrior Cats* roleplay, for Windows and Android. Create sheets for your cats
(stats, skills, likes, personality, appearance and story), build their family tree, record the events of their life on a
timeline, and share them as an image, a PDF, Discord text or a link.

![Starlogs - your roleplay journal](docs/portada.png)

The whole app is available in English and Spanish. The pictures on this page show the Spanish version.

## Download

### 👉 [Go to the download page](https://github.com/Luckyserval/starlogs/releases/latest)

1. Open the link above.
2. Under **Assets**, click **Starlogs.exe**, or **Starlogs.apk** if you are on Android, to download it.
3. Open it and you're ready: there is nothing else to install, neither Rust nor any other program.

Want to skip the steps? [⬇ Direct .exe download](https://github.com/Luckyserval/starlogs/releases/latest/download/Starlogs.exe)

It runs on 64-bit Windows 10 and 11. Because the program is not signed, Windows may show
“Windows protected your PC”; to open it anyway, choose **More info → Run anyway**.

### Android

1. On your phone, open the [download page](https://github.com/Luckyserval/starlogs/releases/latest)
   and tap **Starlogs.apk** ([direct download](https://github.com/Luckyserval/starlogs/releases/latest/download/Starlogs.apk)).
2. Open the downloaded file. Android asks you to allow installing apps from your browser: turn it on and go back.
3. Tap **Install**.

It runs on Android 10 or newer, on 64-bit phones (almost every current one).

### Updates

The app looks for new versions on this page. On Windows it asks and then updates itself; on Android it downloads the
new version when you open it, and Android asks you to confirm the installation. Your characters are kept.

## What it does

- **Characters** saves all your characters automatically as you type. “Export character” creates a `.warriors` file
  with everything in it, images included, to share or back up.
- **Export all** saves all your characters and stickers in a single `.starlogs` file. “Import character” brings them
  back if you reinstall the app or switch devices, without touching the ones you already have.
- **Sharing a link** uploads the character and copies a link that lasts 3 days; after that the copy is deleted automatically.
  Tapping it opens a page with the name and portrait, and its button opens the app to import it as a new character.
  If tapping it doesn't open the app, “Open copied link” imports it from the clipboard. Anyone with the link can see it while it lasts.
- **Stats** go up and down with − and +; “Edit” lets you drag them to reorder them, or delete them. Below, a radar chart
  shows each stat with its grade in the clan's colors: S with every star, and one letter lower for each one missing.
  Each one goes from 0 to 10 stars, up to the maximum you choose, and you can export an image with just the stats.
- **Servers** keep bases with your server's rules: stars, points, a skill limit, and minimums and maximums depending on
  the clan. Create them in Characters, and a padlock on the sheet locks or unlocks them.
  You can also write a skill for each clan, which its cats get ready-made. “Export server rules” gives you a link for
  your group, which doesn't expire, and each person pastes it in “Import server rules”. You can also save them to a file.
- **Illnesses**, in Appearance, keeps your character's, with a name and an explanation of the symptoms.
- **Likes and personality** brings together likes, dislikes and an optional box to describe your character's personality,
  which appears on the sheet only if you write something. Text boxes scroll, so you can write as much as you want.
- **Home** shows your latest cat, the tab where you left off and your recent characters. If you prefer a simple menu,
  you can change it in Settings.
- **Charactermancer** guides you through creating a character step by step.
- **Family tree** brings your character's family together on a borderless canvas: add new cats or bring in the ones you
  have already saved, move them around as you like and download the tree as an image.
  On Windows, Delete removes the selected cat and Ctrl+Z brings it back.
- **Timeline** puts the events of their life in order; tap one to tell what happened in detail.
- **Import sticker** adds images to the sheet and remembers them under “My stickers”.
- **Style** changes the banner (a landscape for each affiliation or your own image, which you can crop and adjust), the fonts,
  light or dark paper, and the sheet's colors with a color wheel; “Reset all to the clan's” undoes the color changes.
- **English or Spanish**: the first time you open the app, a welcome screen lets you choose the language.
- **Settings** changes the language, the app's color (Starlogs, Forest, Ocean, Sand, Plum, Midnight, Slate, Christmas or New Year), each with its own background drawing,
  the window finish (matte, glass, neutral or high contrast), light or dark mode and whether the app looks for new versions
  by itself, and has a **Contact** section with my Discord username and the server.
- **Bug reports and suggestions**: from Settings you can tell me what went wrong or what you would like, with up to 3 screenshots.
  It reaches me directly, without leaving the app or creating an account. Your characters are not sent.
- **What's new**: after an update, a window tells you what changed. You can find it again in Settings,
  under **Patch notes**.
- **PNG image** and **PDF** export the sheet without the story. The PNG is always smaller than 19 MB.
- **Copy image** gets it ready to paste into Discord with Ctrl+V. On Android, **Share image** sends it to Discord
  or another app, and saved files go to Downloads/Starlogs.
- **Discord text** copies the sheet with formatting, in messages of up to 2000 characters.
- **Story** splits itself into parts of up to 2000 characters, each with its own button.
- On Windows, your data is stored in `%APPDATA%\Starlogs`. Deleting a character or a stat asks for confirmation: deletion is permanent.

Shortcuts: Ctrl+N new, Ctrl+O import character, Ctrl+S save now, Ctrl+E export PNG, Ctrl+V paste a sticker
(after clicking the sheet), Delete removes the selected image.

## Sample sheet

![Sample sheet](docs/ficha.png)

## Banners

Each affiliation has its own landscape, including the Loner and the Rogue, and you can also use your own image.

![Banners for each clan](docs/banners.png)

## Building (programmers only)

You don't need any of this to use the app. To build it from source you need [Rust](https://rustup.rs). On Windows, `compilar.ps1` builds with the GNU toolchain, without Visual Studio,
and leaves `Starlogs.exe` in the parent folder:

`powershell -ExecutionPolicy Bypass -File compilar.ps1`

With any other toolchain, `cargo build --release` is enough.

`compilar-android.ps1` builds and signs `Starlogs.apk`. It needs Java 17, the Android kit
(platform 36, build-tools 36 and NDK 30) and `rustup target add aarch64-linux-android`. The signing key is created
outside the repository the first time.

| File | Contents |
|---|---|
| `ui/app.slint` | Interface |
| `src/lib.rs` | State and actions |
| `src/plataforma/` | Windows and Android specifics (files, clipboard, sharing) |
| `src/actualizar.rs` | Finding and installing new versions |
| `src/enlaces.rs`, `web/` | Links to share characters and the page that opens them |
| `src/idioma.rs`, `traducciones/` | English texts (one `.po` file for the interface and the code) |
| `parches/` | Copy of a part of Slint with a fix for the Android keyboard (see `parches/LEEME.md`, in Spanish) |
| `android/` | Manifest, Java code and icon of the Android app |
| `src/dibujo.rs` | Drawing the sheet |
| `src/dibujo/escena.rs` | Banner landscapes |
| `src/texto.rs` | Fonts, line breaking and emoji |
| `src/exportar.rs` | PNG, PDF and Discord text |
| `src/tema.rs` | Colors, emblems, ranks and breeds |
| `src/modelo.rs` | Data and the `.warriors` file |
| `src/almacen.rs` | Saved characters, stickers and settings |
| `src/ventana.rs` | Window themes |

Interface made with [Slint](https://slint.dev). Fonts under the SIL OFL license (`assets/fonts/licencias`).
A fan project, not officially affiliated with Erin Hunter or their publishers.
