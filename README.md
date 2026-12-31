<div align="center">

<img src="pictures/banner.png" width="80%" alt="Dew, a small glass drop that holds out a file">

### Your newest files, one key away from any upload window

Click Upload on a website and Dew shows the files you just downloaded, saved or captured.<br>
Pick one, and it is handed over. No more digging through folders.

**[Download for Windows](https://github.com/ayanmal1k/Dew/releases/latest/download/Dew-Setup.exe)**
&nbsp;·&nbsp; [All versions](https://github.com/ayanmal1k/Dew/releases)
&nbsp;·&nbsp; [Report a problem](https://github.com/ayanmal1k/Dew/issues)

</div>

<img src="pictures/demo.gif" width="100%" alt="A website asks for a photo. Dew opens under the upload window, the arrow keys pick Beach sunset.jpg, Enter uploads it.">

| Choose with the arrow keys | Nothing new yet |
| :---: | :---: |
| <img src="pictures/choose.gif" alt="Dew runs along the files to the chosen one"> | <img src="pictures/nothing.png" alt="Dew looks a little lost, because there are no new files"> |
| **Installed in a second** | **Settings on glass** |
| <img src="pictures/installed.png" width="300" alt="The card that says Dew is installed"> | <img src="pictures/settings.png" width="300" alt="The settings card with a switch for each option"> |

## Features

- **Opens by itself** by the upload window, or only when you press Ctrl + Alt + V. You choose.
- **Five newest files** from Downloads, Screenshots and Desktop, with the same small pictures File Explorer shows.
- **All from the keyboard:** arrow keys, Enter, done. Or click a file.
- **Steps aside** as soon as you type a file name, press Tab or click elsewhere.
- **Never touches "Save as"** windows or folder pickers, so it cannot overwrite a file.
- **Real glass:** it blurs and bends what is behind it. There is no web page inside, just a small program written in
  Rust.
- **Stays on your computer:** Dew makes no network connections.

## Install

**[Download Dew-Setup.exe](https://github.com/ayanmal1k/Dew/releases/latest/download/Dew-Setup.exe)** for 64-bit
Windows. It was made and tested on Windows 11.

1. Run `Dew-Setup.exe`. It installs for your user only: no administrator rights, no questions, about a second.
2. Dew is new and not signed, so Windows may say that it protected your PC. Choose **More info → Run anyway**.
3. A glass card says that Dew is installed. Switch on **Start with Windows** there if you want it every day.

To update, run a newer `Dew-Setup.exe`. Your settings stay.

To remove Dew, open **Settings → Apps → Installed apps** in Windows and uninstall it there. That takes its settings
along and leaves your own files alone.

## Use it

Click Upload on any website, and Dew opens.

| Key | What it does |
| :-- | :-- |
| <kbd>←</kbd> <kbd>→</kbd> | Choose a file |
| <kbd>Enter</kbd> or a click | Upload it |
| <kbd>Esc</kbd> | Close Dew and keep the upload window |
| <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>V</kbd> | Open or close Dew yourself |

Enter uploads the chosen file, also when Dew opened by itself. The shortcut only works while an upload window is in
front. Everywhere else it still belongs to your other programs.

For the settings, click the drop next to the clock, or start Dew again from the Start menu. A right click on the drop
shows them as an ordinary menu.

## Good to know

- Works with the standard Windows upload window. It is tested with Edge and Chrome. Firefox has not been tested yet.
- Programs that draw their own file window are not supported, and neither are programs that run as administrator.
- Screen readers cannot read the glass yet. They can use the menu of the drop.
- Folders inside Downloads, Screenshots and Desktop are not searched. Unfinished downloads, empty files, hidden files
  and shortcuts are left out.

## Build and test

You need [Rust](https://rustup.rs) on Windows. Dew is built with the `x86_64-pc-windows-gnu` toolchain, which also needs
MinGW-w64.

```powershell
cargo build --release
cargo test
```

The result is `target\release\dew.exe`. Give a copy a name with "setup" in it, and it is the installer.

The tests in `tests` open real upload windows and browsers and press real keys, so leave the mouse and keyboard alone
meanwhile. They need [Node.js](https://nodejs.org), Edge and Chrome, and use their own settings and shortcut.

```powershell
cargo build --release --examples
node tests/panel.mjs target/release/dew.exe itself
node tests/panel.mjs target/release/dew.exe shortcut
node tests/panel.mjs target/release/dew.exe card
node tests/real_windows.mjs target/release/examples/hand.exe
powershell -ExecutionPolicy Bypass -File tests/setup.ps1 target\release\dew.exe
```

Ideas, problems and pull requests are welcome.

## License

[MIT](LICENSE)
