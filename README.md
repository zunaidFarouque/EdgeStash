<div align="center">

<img src="docs/assets/logo.png" alt="EdgeStash Logo" width="112" />

# EdgeStash

**Ultra-Low-Latency Edge Drawers, Liquid-Drop Alerts &amp; Window Stashing for Windows 11/10**

<img src="docs/assets/banner.svg" alt="EdgeStash Banner" width="100%" />

[![CI](https://github.com/zunaidFarouque/EdgeStash/actions/workflows/ci.yml/badge.svg)](https://github.com/zunaidFarouque/EdgeStash/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Platform: Windows 10 / 11](https://img.shields.io/badge/Platform-Windows%2010%20%7C%2011-0078d4.svg?logo=windows)](https://microsoft.com/windows)
[![Rust: 2024 Edition](https://img.shields.io/badge/Rust-2024%20Edition-dea584.svg?logo=rust)](https://www.rust-lang.org)
[![Privilege: asInvoker](https://img.shields.io/badge/Privilege-asInvoker%20(Standard%20User)-success.svg)](#security--least-privilege)
[![Zero Idle CPU](https://img.shields.io/badge/Idle%20CPU-0.0%25%20(Event--Driven)-brightgreen.svg)](#real-time-performance--daw-safety)

<p align="center">
  <a href="#key-features">Key Features</a> •
  <a href="#architecture">Architecture</a> •
  <a href="#quick-start">Quick Start</a> •
  <a href="#cli-reference">CLI Reference</a> •
  <a href="#configuration">Configuration</a> •
  <a href="#faq">FAQ</a>
</p>

</div>

---

## Why EdgeStash?

EdgeStash brings fluid, gesture-driven window stashing and sliding edge drawers to the Windows desktop—engineered from the ground up in pure Rust for power users, software engineers, and real-time audio/VJ performers.

Instead of minimizing windows into the taskbar or overcrowding virtual desktops, EdgeStash tucks your active tools (File Explorers, terminals, reference documentation, audio plugins) directly into the perimeter edges of your displays. Peek or slide them into focus with an **Edge Bump**, a circular **Corner Churn**, or drag-and-drop stashing zones, and let them tuck away automatically when you're done.

### Real-Time Performance & DAW Safety

Most desktop customization utilities run continuous background polling loops, consume dozens of megabytes of RAM, or periodically trim process working sets—introducing thread stalls and **Deferred Procedure Call (DPC) latency spikes** that cause audio dropouts (pops and clicks) in Digital Audio Workstations (Ableton Live, Bitwig, FL Studio, Pro Tools) and frame drops in real-time visualizers (TouchDesigner, Resolume).

**EdgeStash is built differently:**
- **0.0% Idle CPU**: Pure event-driven execution using native Win32 window hooks and named pipe IPC. Zero `while true` busy loops. Zero background polling ticks.
- **Zero Allocations in Mouse Path**: Low-level hook (`WH_MOUSE_LL`) executes in sub-microsecond time with zero heap allocations (`Box`, `Vec`, `String`) and zero thread contention.
- **DPC Latency Free**: No aggressive page trimming (`SetProcessWorkingSetSize(-1, -1)`) that triggers hard page faults.
- **Least-Privilege Security**: Runs purely as standard user (`asInvoker`). Never nags for UAC elevation or Administrator permissions.

---

## Key Features

- **Corner Churn, Edge Bump & Edge Hover**: Swirl the cursor in any screen corner (`CornerSlide`), bump an edge (`EdgeBump`), or hover to reveal stashed drawers—complete with a live toggleable **Corner Zone Visualizer** in Settings.
- **Hotkey & Mouse-Only Drag-to-Stash**: Drag any window while holding `Shift` (or **Left-Drag + Hold Right-Click** for mouse-only stashing) to immediately illuminate multi-edge and corner drop zones; release left-click on a zone to stash or bind it.
- **Top Bar Switcher & Mac-Style Edge Pills**:
  - **Top Bar Pills**: `Top Bar Icons` and `Top Bar Icons + Name` embed interactive window-switcher pills directly inside the `28 px` drawer header next to `[Close | Unstash | Pin]`.
  - **Edge Notches**: `App Icons Stack`, `Minimal Line`, and `Hidden` modes rendered as pure-black, borderless Mac-style edge notches via Direct2D & DirectComposition.
- **Tab-Like Ergonomics & Zero-Lag Scroll Switching**:
  - **Middle-click** any Top Bar pill to unstash that slot (`Shift + Middle-click` to close the app).
  - **Drag-to-reorder** slots directly on the Top Bar or `App Icons Stack` pill.
  - **Mouse-wheel** anywhere on the Top Bar or edge scroll line with **wheel coalescing**, **rapid-scroll preview/settle**, and **non-blocking interruptible transitions**.
- **Liquid-Drop Attention & Close Notifications**: Pure-black, edge-attached liquid-drop notch triggered by `FlashWindowEx` or unread title badges (e.g. `(1) Messenger`), with click-to-open.
- **Window Rules & Auto-Stash Profiles**: Automatically stash specific apps on launch (e.g. `Discord.exe` to Right/Left edge) or exclude apps/games from stashing.
- **Dual Presentation Modes**:
  - *Floating Overlay / Floating Pinned*: Smooth sliding drawer hovering above existing windows.
  - *Native Work Area Dock (AppBar)*: Dynamically reserves desktop work area so maximized windows respect the docked utility.
- **Per-Monitor DPI & Explorer Recovery**: Full Per-Monitor V2 DPI scaling across mixed-DPI displays, named preset management, and automatic `TaskbarCreated` tray recovery if `explorer.exe` restarts.

---

## Architecture

EdgeStash is structured as a modular workspace of four decoupled Rust crates:

```mermaid
flowchart TD
    subgraph UserSpace["Windows Desktop User Session"]
        Cursor["Mouse & Gesture Input"]
        WinDWM["Windows DWM & Explorer"]
    end

    subgraph CoreEngine["EdgeStash Engine"]
        Daemon["edgestash-daemon.exe\n(Win32 Low-Level Hooks & State Machine)"]
        IPC["crates/edgestash-ipc\n(Named Pipe Protocol & Geometric Math)"]
        UI["edgestash-ui.exe\n(DirectComposition / Direct2D Settings Host)"]
        CLI["edgestash.exe\n(Command Line Interface)"]
    end

    Cursor -->|WH_MOUSE_LL| Daemon
    WinDWM <-->|SetWindowPos / AppBars| Daemon
    Daemon <--->|\\.\\pipe\\edgestash-ipc| IPC
    CLI <--->|Named Pipe Requests| IPC
    UI <--->|Named Pipe Settings Sync| IPC
```

| Crate | Responsibility |
| :--- | :--- |
| **`edgestash-ipc`** | Geometry math, slot state machines, serialization, and asynchronous named pipe protocol. |
| **`edgestash-daemon`** | Low-level Win32 hooks (`WH_MOUSE_LL`), gesture detection algorithms, window manipulation, and Z-order management. |
| **`edgestash-cli`** | Command-line utility (`edgestash.exe`) for terminal scripts, hotkey daemons, and querying status. |
| **`edgestash-ui`** | High-DPI Fluent-styled configuration window and system tray icon host powered by DirectComposition. |

---

<!--
TODO: Visual Showcase (Uncomment when demo GIFs / screen captures are recorded in docs/assets/)
See docs/assets/README.md for capture specifications and suggested scenarios.

## Visual Showcase

| Corner Churn Gesture | Edge Bump Peek |
| :---: | :---: |
| ![Corner Churn Demo](docs/assets/banner.svg) | ![Edge Bump Demo](docs/assets/banner.svg) |
| *Swirl cursor into corner to reveal stashed Explorer* | *Bump perimeter to peek drawer with zero latency* |

| Drag-and-Drop Stashing | Fluent Settings Manager |
| :---: | :---: |
| ![Drop Zones Demo](docs/assets/banner.svg) | ![Settings UI Demo](docs/assets/banner.svg) |
| *Visual drag previews remain crisp and visible* | *Customize edge zones, churn sensitivity, and hotkeys* |
-->

---

## Quick Start

<!--
TODO: Precompiled Release (Uncomment once first git tag such as v0.1.0 is published via release.yml)
### Option A: Precompiled Release (Recommended)

1. Download the latest `EdgeStash-vX.Y.Z-x86_64-pc-windows-msvc.zip` from [Releases](https://github.com/zunaidFarouque/EdgeStash/releases).
2. Extract the archive into a folder (e.g. `C:\Tools\EdgeStash` or `%LOCALAPPDATA%\Programs\EdgeStash`).
3. Run `edgestash-daemon.exe`. The EdgeStash icon will appear in your system tray.
-->

### Build from Source

#### Prerequisites
- Windows 10 (Build 19041+) or Windows 11
- [Rust 1.85+ with MSVC toolchain](https://www.rust-lang.org/tools/install)
- Visual Studio C++ Build Tools (Windows SDK)

```pwsh
# 1. Clone the repository
git clone https://github.com/zunaidFarouque/EdgeStash.git
cd EdgeStash

# 2. Run the automated test suite
cargo test --workspace -- --test-threads=1

# 3. Build optimized release binaries
cargo build --release

# 4. Launch the daemon
.\target\release\edgestash-daemon.exe
```

### Launch on Windows Startup

To automatically run EdgeStash when logging into Windows:
1. Press <kbd>Win</kbd> + <kbd>R</kbd>, type `shell:startup`, and press <kbd>Enter</kbd>.
2. Create a shortcut to `edgestash-daemon.exe` inside the Startup folder.

---

## CLI Reference

The companion CLI `edgestash.exe` allows you to control the daemon from scripts, Windows Terminal, or third-party hotkey utilities (e.g., AutoHotkey, PowerToys Run):

```pwsh
# Check daemon health, active monitor count, and stashed slots
edgestash status

# Stash the currently active foreground window to the left edge
edgestash stash --edge left

# Toggle the drawer on the right edge
edgestash toggle --edge right

# Cycle through windows in slot 1
edgestash cycle --slot 1

# Switch display presentation between Floating Overlay and AppBar Dock
edgestash dock-mode --mode floating
edgestash dock-mode --mode appbar

# Reload configuration from disk
edgestash reload

# Gracefully terminate the background daemon
edgestash shutdown
```

---

## Configuration

EdgeStash loads its configuration from `%APPDATA%\EdgeStash\config.toml` (auto-created on first run if missing) and supports named presets via **EdgeStash Settings**:

```toml
gesture_mode = "CornerSlide"
transition_style = "FloatAndFade"
open_duration_ms = 80
close_duration_ms = 80

dock_mode = "FloatingOverlay"
edge_pill_style = "Hidden" # MinimalLine | AppIconsStack | TopBarIcons | TopBarIconsAndName | Hidden
auto_hide_pill = true
show_attention_pill = true

enable_drag_drop_zones = true
drag_drop_require_modifier = true
drag_drop_modifier_key = "Shift"
drag_drop_right_click_modifier = true

area_aware_edge_scroll = true
scroll_trigger_line_only_when_open = true

[hotkeys]
stash_left = "Ctrl+Alt+Shift+Left"
stash_right = "Ctrl+Alt+Shift+Right"
stash_top = "Ctrl+Alt+Shift+Up"
stash_bottom = "Ctrl+Alt+Shift+Down"
toggle_active = "Ctrl+Alt+\\"
group_active = "Ctrl+Alt+G"
unstash_active = "Ctrl+Alt+U"

[[window_rules]]
process_name = "Discord.exe"
enabled = true
[window_rules.action.AutoStash]
edge = "Right"
dock_mode = "FloatingOverlay"
```

---

## Frequently Asked Questions

<details>
<summary><strong>Why doesn't EdgeStash require Administrator privileges?</strong></summary>

EdgeStash is designed around the **Principle of Least Privilege** (`asInvoker`). Running as Administrator is an unnecessary security risk for desktop enhancement tools. Standard user execution ensures UIPI integrity barriers remain active, protecting your machine against privilege escalation vulnerabilities.
</details>

<details>
<summary><strong>Will EdgeStash interfere with ASIO audio or low-latency DAWs?</strong></summary>

**No.** EdgeStash is explicitly optimized for music production and live VJ workstations. The low-level mouse hook avoids dynamic heap allocations, synchronization locks, and periodic thread wakeups. When idle, CPU utilization is 0.00%, ensuring zero DPC latency spikes or audio buffer underruns.
</details>

<details>
<summary><strong>What happens if Windows Explorer crashes or restarts?</strong></summary>

EdgeStash subscribes to the system-wide `TaskbarCreated` broadcast message. When `explorer.exe` restarts, EdgeStash automatically reinstates its system tray icon using Windows `ChangeWindowMessageFilterEx` to cross UIPI message boundaries cleanly.
</details>

<details>
<summary><strong>Does it support multi-monitor setups with different DPI scalings?</strong></summary>

**Yes.** EdgeStash uses Windows Per-Monitor V2 DPI awareness. Edge boundaries, corner churn angles, and drop zones adapt dynamically to the DPI scaling factor and resolution of each individual display.
</details>

---

## Contributing

Contributions are welcome! Please read our [Contributing Guide](CONTRIBUTING.md) and [Code of Conduct](CODE_OF_CONDUCT.md) before submitting pull requests.

To run the test suite and linters locally:
```pwsh
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace -- --test-threads=1
```

---

## License & Security

- **License**: Distributed under the [MIT License](LICENSE). Copyright &copy; 2026 Zunaid Farouque.
- **Security Policy**: For vulnerability disclosure, see [SECURITY.md](SECURITY.md).
