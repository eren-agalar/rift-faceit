<p align="center"><img src="assets/rift.png" width="88" alt="Rift"></p>
<h1 align="center">Rift</h1>
<p align="center"><strong>Use Chrome extensions on FACEIT and leave more memory for CS2.</strong><br>Windows x64 · Rust · WebView2 · MIT</p>
<p align="center"><a href="https://github.com/eren-agalar/rift-faceit/releases/latest/download/Rift-Setup.exe"><strong>⬇ Download Rift for Windows</strong></a>　·　<a href="https://github.com/eren-agalar/rift-faceit/releases/latest">Release notes</a>　·　<a href="#measurements">Memory tests</a>　·　<a href="https://github.com/eren-agalar/rift-faceit/issues">Report an issue</a></p>

## Why we built Rift

We couldn't install the Chrome extensions we wanted in the FACEIT desktop app. It also used more RAM than we wanted on our PC. Switching to a browser gave us extensions, but the browser still took up memory we wanted to leave available for CS2.

**Our main goal is to run compatible Chrome extensions on FACEIT while keeping RAM use low, especially during a match.** Rift includes a memory report so you can check what it actually uses on your machine.

> We haven't benchmarked Rift, the official client and a browser under identical conditions. Memory savings depend on the page, your extensions and your system. Our [test results](#measurements) include a case where RAM use went up.

![Rift panel with FACEIT, extension controls and the Chrome Web Store search box](docs/images/preview.png)

## 🚀 Install and sign in

1. Download [Rift-Setup.exe](https://github.com/eren-agalar/rift-faceit/releases/latest/download/Rift-Setup.exe) on Windows 10 or 11 x64. Close older copies of Rift. Check the file before running it.
2. **Choose your language** when Setup opens. English is selected by default on a new installation. The installer and Rift support **English, Turkish, German, French, Spanish and Russian**.
3. Select a folder and finish installation. Launch Rift from the Start menu. Rift opens FACEIT and uses the site's own sign-in button for visitors. Check that the toolbar shows `accounts.faceit.com` before entering credentials. FACEIT may ask for a security check or cookie preferences. If you're already signed in, you stay on the home page.
4. Open **Extensions** in the top right to access the Rift panel. Choose **Settings and help → Language** to change languages, then restart Rift. The **Start screen** menu lets you start in the panel instead.

Rift requests your selected language from FACEIT and the Chrome Web Store. Websites, security prompts, third-party extensions and Windows dialogs may follow their own language preferences. GitHub release summaries are in English. A silent update keeps the selected language. An in-app update from the original 1.6 series retains Turkish until you change it.

### Before you run Setup

Rift uses [Microsoft Edge WebView2](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) to display FACEIT inside its own window. You may see `msedgewebview2.exe` processes in Task Manager. If the runtime is missing, install Microsoft's Evergreen Runtime x64 separately.

**The installer has no Windows Authenticode signature.** Windows may display an unknown publisher warning. Check the download source and compare the [PowerShell file hash](https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.utility/get-filehash) with the SHA-256 in the [release notes](https://github.com/eren-agalar/rift-faceit/releases/latest). If they differ, do not run the file.

```powershell
Get-FileHash .\Rift-Setup.exe -Algorithm SHA256
```

## 🧩 Add an extension

Search by name in the **Chrome Web Store** section. You can also paste the extension's store link or ID. Open its listing, choose **Install in Rift**, review the permissions and select **Allow and install**. Enable, disable or remove it in the panel.

Rift checks the CRX3 package signatures and extension ID. It supports compatible Manifest V3 extensions. Some Chrome APIs, toolbar features and sign-in methods may be unavailable. The Rift updater only updates Rift. Reinstall an extension to update it.

**Only install extensions you trust.** They can read or change data on permitted pages. Signature checks do not establish how an extension will behave. If a page stops working, try disabling extensions and turning off **Limit ad and analytics scripts** before reloading.

<details>
<summary>See the permission review and extension performance screens</summary>

![Extension permissions shown before installation](docs/images/review.png)
![CPU and RAM samples for a test extension](docs/images/perf.png)

</details>

## 🎮 Check memory use during CS2

| Feature | What it does |
| --- | --- |
| Low memory mode | When Rift detects `cs2.exe` or you minimize Rift, it asks WebView2 to use less memory. Rift can pause certain muted videos and looping promotional animations in the background. |
| CS2 RAM report | Tracks Rift and its WebView2 child processes. The report excludes CS2 and other apps. It shows the last sample, average, peak and sample count. |
| Measure usage | Takes two samples about three seconds apart. Rift attributes CPU and RAM only to processes it can associate with one extension. A dash means no separate measurement was available. Scripts that share a page process may be missing from an extension's row. |

**Try a comparison on your PC.** Use the same page and window state for two sessions of several minutes each. Disable extensions in the first session. Save the report before the next run, then enable only the extension you want to measure. Compare the average private physical RAM after the first minute. A brief low reading can rise again when you reopen the window, load content or run an extension. The different memory rows overlap, so don't add them together.

<a id="measurements"></a>
### What we measured

These are historical results from one Windows PC with eight logical processors. We compared **Rift 1.4 and 1.5**. These figures do not measure the current release.

| Measurement | Rift 1.4 | Rift 1.5 |
| --- | ---: | ---: |
| Average private physical RAM during the early sampling window | 184.1 MiB | 203.1 MiB |
| Private physical RAM around 40 seconds | 81.1 MiB | 76.1 MiB |
| Average share of total CPU capacity | 0.919% | 0.129% |
| Median initial FACEIT load | 626 ms | 570.5 ms |
| Median navigation to the CS2 section | 654 ms | 644.5 ms |

**Early average RAM rose by 19 MiB.** The later samples were about 5 MiB lower. These short runs cannot predict memory use across a match. The 9.5 ms navigation difference was smaller than our sampling interval.

<details>
<summary>Test conditions and limitations</summary>

We ran two roughly 28-second sampling windows per version, collecting CPU and memory every two seconds with CS2 running. The Turkish FACEIT home page was in the background. Each run used a clean, signed-out profile without extensions. We did not measure in-game FPS.

For navigation we alternated between the versions, starting each six times. Initial load ran from application startup to the WebView2 load event. After a click we looked for the destination content about every 30 ms. The longest transition to the CS2 section took 1.83 seconds in 1.5.

</details>

## 🔄 Updates

Rift 1.6 and later check the latest stable GitHub release about 12 seconds after startup and every six hours while open. Automatic checks wait while CS2 runs. Rift verifies signed release information, downloads the installer in the background and checks its size and SHA-256 digest.

Choose **Later** to defer or **Close and update** to install. The installer restarts Rift after a successful update. Installation is blocked while CS2 is running. Open **Settings and help** to disable automatic downloads or **Check for updates** manually. If you're on 1.5 or earlier, run Setup once to upgrade.

<details>
<summary>Preview the update prompt</summary>

The version and summary below are examples. See [published releases](https://github.com/eren-agalar/rift-faceit/releases) for available versions.

![Rift update prompt with options to defer or install](docs/images/upgrade.png)

</details>

## 🔐 Privacy and independence

- **Local files.** The default installation folder is `%LOCALAPPDATA%\Programs\Rift`. Rift stores the language selection beside the executable in `rift-language.txt`. Profiles, settings, extensions, update files and `Rift-CS2-RAM.md` live under `%LOCALAPPDATA%\Rift` unless you set `RIFT_DATA_DIR` to an absolute path. Uninstalling preserves that data folder. Your [WebView2 profile](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/user-data-folder) can contain sign-in cookies. Keep it private.
- **Sign-in.** Rift looks for the visitor sign-in button on the FACEIT home page. Its routing code does not read passwords, cookies or session tokens. If the page changes or loads slowly, you may need to select the button yourself.
- **Connections.** Rift connects to FACEIT and the services its pages load, Google for the store and GitHub for updates. Rift does not send memory reports to the developer. WebView2, websites and extensions have their own data policies.
- **Independent project.** FACEIT and Valve do not develop or endorse Rift. Rift checks the Windows process list to detect CS2. It does not modify game files or replace FACEIT Anti-Cheat. Run Anti-Cheat separately where required. Review platform rules and any extensions you install. We cannot guarantee account safety or immunity from penalties.
- **Support.** When [reporting an issue](https://github.com/eren-agalar/rift-faceit/issues), include the Rift, Windows and WebView2 versions, selected language and steps to reproduce. Remove personal details, cookies and access tokens.

## 🛠 Build from source

Use Windows x64 with Rust MSVC, Visual Studio C++ Build Tools and the Windows SDK. Generating the installer also requires PowerShell 7 and Inno Setup 6.

```powershell
cargo test --locked
cargo build --release --locked
.\scripts\Build-Setup.ps1
```

[MIT license](LICENSE) · [Third-party notices](THIRD-PARTY-NOTICES.txt) · [Release and signing guide](RELEASING.md) · [Updater source](src/update.rs)

The MIT license covers Rift's own code. FACEIT, CS2 and Chrome belong to their respective owners.
