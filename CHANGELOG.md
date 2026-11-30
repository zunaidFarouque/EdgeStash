# Changelog

All notable changes to **EdgeStash** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-11-30

### Added
- **Core Engine & Win32 Daemon (`edgestash-daemon`)**:
  - Event-driven `WH_MOUSE_LL` & `SetWinEventHook` window stashing engine with `0.0%` idle CPU and standard-user (`asInvoker`) execution.
  - Gesture triggers: `CornerSlide` (directed corner churn with optional live corner zone visualizer), `EdgeBump`, and `EdgeHover`.
  - Dual presentation modes: `FloatingOverlay`, `FloatingPinned`, and `NativeWorkAreaDock` (AppBar).
  - Visual drag-and-drop stashing with `Shift + Drag` and toggleable mouse-only `Left-Drag + Hold Right-Click` multi-edge drop-zone previews.
  - Pure-black, borderless Mac-style edge notches and liquid-drop notifications for `FlashWindowEx` / unread title badges with click-to-open and close animations.
  - Top Bar switcher modes (`TopBarIcons`, `TopBarIconsAndName`) inside the `28 px` drawer header, with middle-click to unstash (`Shift + Middle-click` to close), scroll-to-cycle, and drag-to-reorder slots.
  - Wheel coalescing, rapid-scroll preview/settle, and non-blocking interruptible window transitions.
  - Per-process `WindowRule` profiles (`AutoStash` and `Exclude`) triggered on `EVENT_OBJECT_SHOW`.
  - Crash recovery manifest, Per-Monitor V2 DPI awareness, Virtual Desktop scoping, and Explorer `TaskbarCreated` tray recovery.
- **Settings UI (`edgestash-ui`) & CLI (`edgestash-cli`)**:
  - Hardware-accelerated DirectComposition settings manager with live gesture/pill previews, named presets, and window rule editor.
  - Scriptable `edgestash` CLI over `\\.\pipe\edgestash-ipc`.
- **Branding**:
  - Custom EdgeStash HUD squircle logo (`docs/assets/logo.png`, `assets/edgestash.ico`) embedded in the system tray icon and Settings window.
