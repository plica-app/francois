# Capture — regenerating the README and docs screenshots and the GIF

Everything under `docs/public/screenshots/` is captured from the real frontend
running against a **fake fleet**, not from a live session. A real capture would
leak whichever repo happened to be open, cost a live turn, and never reproduce
the same frame twice.

The fake fleet lives in `src/demo/` and is gated behind `VITE_FRANCOIS_DEMO=1`.
The flag is a compile-time constant, so a normal `npm run build` drops the whole
module — nothing here ships (`no-demo.test.mjs` guards that).

| File | Used by |
|---|---|
| `francois.gif` | README hero |
| `session.png`, `session-light.png` | README, docs |
| `changes.png`, `github.png`, `orchestrator.png` | docs |

## 1. Serve the webview in demo mode

```bash
VITE_FRANCOIS_DEMO=1 npm run dev -- --port 1520 --strictPort
```

No Rust build and no native window: the demo backend intercepts `ipc()` and the
event streams in `src/lib/api.ts` (plus the shell's two call sites), so no
`claude` process is spawned and no repo is read. On boot it also seeds the
localStorage keys that decide the opening view, so every run starts identically.
A timeline then plays whole turns on a loop: streamed prose, tool steps, agent
steps, a rising context meter. The app is never a still frame.

## 2. Capture

`capture-web.mjs` starts a headless Chrome (or Edge; set `CHROME_PATH` to pick
one), drives it over the DevTools protocol and writes PNGs. It has no
dependencies — Node 22+ for the built-in `WebSocket`. A scenario is a module
that default-exports `async (page) => { … }`; `page` offers `click`, `key`,
`type`, `wait`, `waitFor`, `shot` and `record`. Click targets are a CSS
selector, `text=Label`, or `.scope >> Label`.

The stills, at 2x so they stay sharp:

```bash
node scripts/capture/capture-web.mjs scripts/capture/stills.mjs \
  --scale 2 --out docs/public/screenshots
```

The GIF frames — 240 frames at 12 fps (20 s), the tour scripted by frame index
in `tour.mjs` (conversation → Changes → Terminal → GitHub → an orchestrator's
fleet → the command palette):

```bash
node scripts/capture/capture-web.mjs scripts/capture/tour.mjs --width 1280 --height 800
```

The Chrome profile is created in the OS temp directory on purpose: inside the
repo, Vite's watcher trips over Chrome's locked files and the dev server dies.

## 3. Encode

```bash
cd .capture
ffmpeg -y -framerate 12 -i frames/f%04d.png -filter_complex \
  "fps=12,scale=1000:-1:flags=lanczos,split[a][b];\
   [a]palettegen=max_colors=128:stats_mode=diff[p];\
   [b][p]paletteuse=dither=bayer:bayer_scale=3:diff_mode=rectangle" \
  -loop 0 francois.gif
cp francois.gif ../docs/public/screenshots/
```

About 2 MB at 1000px wide, which is small enough to lead a README and still
legible. **Look at the result before committing it** — a renamed class in the
app makes a cue miss, and the scenario fails loudly only when a target is gone,
not when it moved.

`.capture/` is scratch space and is gitignored.

## The native window

`capture-window.ps1` grabs the real Tauri window on Windows with
`PrintWindow(PW_RENDERFULLCONTENT)` — the only reliable path for a
GPU-composited WebView2 window — for the rare shot that needs the system title
bar. Run the app with `VITE_FRANCOIS_DEMO=1 npm run dev:app` first:

```powershell
./scripts/capture/capture-window.ps1 -Title 'orbit-api' -Out .capture/shot.png
```

It also takes `-OutDir`, `-Frames`, `-Fps` and a `-Script` of timed clicks and
keys in captured-frame coordinates; measure those on a fresh frame, they change
with every layout change.
