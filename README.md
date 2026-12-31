# Dew

Your newest files, one key away from any upload window on Windows.

You download a file or take a screenshot, click Upload on a website, and then have to dig for the file you made a
minute ago. Dew puts your five newest files on a piece of glass right by the upload window. Pick one and it is handed
over.

![Dew by a Windows upload window, with five files to choose from](pictures/panel.png)

## Use it

Download `Dew.exe` from [Releases](https://github.com/ayanmal1k/Dew/releases), put it in a folder where it can stay,
and start it. Dew is not signed, so Windows may warn you the first time.

Then click Upload on any website. The glass appears by itself.

| Key | What it does |
|:--|:--|
| ← → | Choose a file |
| Enter, or click a file | Upload it |
| Esc | Close the glass |
| Ctrl + Alt + V | Open or close it yourself |

Enter uploads the chosen file, also when the glass opened by itself. When you type a file name, press Tab or click
elsewhere, Dew closes and the keys work as usual.

## Settings

<img src="pictures/settings.png" width="300" alt="The settings card, with a switch for each option">

Click the drop next to the clock, or start Dew again. A right click shows the same settings as an ordinary menu.

- **Open by itself**, or only with Ctrl + Alt + V.
- **Start with Windows.** Off until you switch it on.
- **Where to look:** Downloads, Screenshots and Desktop, without the folders inside them. Unfinished downloads, empty
  files, hidden files and shortcuts are left out.

## Good to know

- Dew never touches "Save as" windows or folder pickers, so it cannot overwrite a file.
- It uses the shortcut only while an upload window is in front. Elsewhere Ctrl + Alt + V still belongs to your other
  programs.
- It makes no network connections. Settings are in `%APPDATA%\Dew\settings.txt`.
- It works with the standard Windows upload window, which was tested with Edge and Chrome. Firefox has not been tested
  yet, and programs that draw their own file window are not supported.
- It cannot fill in upload windows of programs that run as administrator.
- The glass cannot be read by screen readers yet. The menu of the drop can.

To remove Dew, switch off "Start with Windows", choose Quit Dew, and delete `Dew.exe` and `%APPDATA%\Dew`.

## Build it

You need [Rust](https://rustup.rs) on Windows. It was built with the `x86_64-pc-windows-gnu` toolchain, which also
needs MinGW-w64.

```
cargo build --release
cargo test
```

The tests in `tests` open real upload windows and browsers and press real keys, so leave the mouse and keyboard alone
while they run. They need [Node.js](https://nodejs.org), Edge and Chrome.

```
cargo build --release --examples
node tests/panel.mjs target/release/dew.exe itself
node tests/panel.mjs target/release/dew.exe shortcut
node tests/panel.mjs target/release/dew.exe card
node tests/real_windows.mjs target/release/examples/hand.exe
```

## License

[MIT](LICENSE)
