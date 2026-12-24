# RustPad

A blazing-fast, open-source macOS Launchpad / Spotlight-inspired launcher for Windows written in Rust.

## Features

- **`Win+Space` override** — intercepts `Win+Space` using a low-level Win32 keyboard hook (`WH_KEYBOARD_LL`) so Windows does not switch your input language.
- **Instant fade-in / fade-out overlay** — stays resident in memory with smooth opacity animation and closes immediately with `Esc` or clicking outside.
- **Fast app & file search** — indexes Start Menu apps plus your **images and documents** (`Desktop`, `Documents`, `Downloads`, `Pictures`), skipping system folders and dev noise (`node_modules`, `.git`, `target`).
- **Live index updates** — watches indexed directories in the background using `notify`.
- **Native drag-and-drop (`CF_HDROP`)** — drag found images or documents straight from RustPad into File Explorer, Discord, Slack, Chrome, or VS Code.
- **Inbuilt Google search** — search Google directly inside RustPad via embedded WebView2 without opening an external browser (`g: your query` or press `Tab`).
- **Inline calculator** — evaluate quick arithmetic like `245*18` right inside the search bar.

## Search Prefixes

| Prefix | Behavior |
| --- | --- |
| *(none)* | Search apps, images, documents, and math |
| `i:` | Filter to images only |
| `d:` | Filter to documents only |
| `g:` or `?` | Open query in inbuilt Google search (WebView2) |

## Requirements

- Windows 10/11 (x64)
- Rust toolchain (`rustc` / `cargo`)
- Microsoft Edge WebView2 Runtime (pre-installed on Windows 11 and most Windows 10 systems)

## Building from Source

```powershell
git clone https://github.com/orbit-omen/rustpad.git
cd rustpad
cargo build --release
.\target\release\rustpad.exe
```

## Running Tests

```powershell
cargo test
```

## Privacy & Indexing Scope

RustPad runs 100% locally. It only scans standard user folders (`Desktop`, `Documents`, `Downloads`, `Pictures`) and Start Menu shortcuts. It does **not** index Windows system directories or hidden folders.

## License

MIT — see [LICENSE](LICENSE).
