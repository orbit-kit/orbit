# Orbit

Orbit is a stripped-down, agent-only fork of [Ardia](https://github.com/ardia-browser/ardia).

## What changed from Ardia

- **Hidden-by-default tab sidebar**: `autoHideTabs` defaults to `true`, edge-hover peek and empty-window peek are disabled, and the toolbar sidebar button defaults off. The sidebar opens only on `Alt+X` (`⌥X`) or when the agent switches/opens a tab.
- **No background tabs / no offscreen tabs**: agent tab opens, `apply` ops, and tab clones run visibly in the foreground tab. The `offscreen` control method is refused.
- **Single-window enforcement**: `windows.create`, `littleArdia.open`, `open_window` (when a window already exists), and window-creating automation commands (`newWindow`, `newIncognitoWindow`, `newLittleArdia`, `reopenClosedWindow`) are refused so the agent works strictly inside one browser window.
- **Camera follow (`orbit-cli`)**: the companion CLI plugin (separate repo) defaults to visible-only tabs, adds `watch <sel> [--say text]` (scroll into view + DevTools highlight + floating pill caption), and auto-shows a brief floating pill on agent actions inside the active page.
- **Lightweight manual CI**: upstream workflows are parked in `.github/workflows-upstream/` so pushing does not trigger heavy CI or engine builds. `.github/workflows/orbit-build.yml` runs on `workflow_dispatch` only (Blacksmith `blacksmith-8vcpu-ubuntu-2404` or standard `ubuntu-24.04`).

## License

Orbit keeps Ardia's licenses intact: GNU General Public License v3 (`LICENSE`), Apache-2.0 for original Ardia source files (`LICENSE.Apache-2.0`), and third-party attributions (`NOTICE`).
