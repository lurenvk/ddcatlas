# ddcatlas

**显示器背面那个按钮，你这辈子不用再按了。**

Your monitor knows which input is which. It just won't tell you.
ddcatlas interrogates it over DDC/CI and writes down what it actually supports —
before you switch into a black screen you cannot switch out of.

<!-- TODO(demo): 录屏 GIF 1 — 手伸到显示器背后摸按钮 → 一次快捷键，画面瞬间切换 -->
<!-- TODO(demo): 录屏 GIF 2 — ddcatlas probe 跑完，终端吐出这台屏的真实能力 -->

Status: **interaction prototype**. The panel runs against a simulated display:
the three-outcome answer model, the watchdog rollback and the verdict logic are
real, the DDC channel is not wired yet. `cargo run` starts it; nothing it does
can touch your hardware.

---

## Why this exists

Switching a monitor's input over DDC/CI is a solved problem —
[monitor-input](https://github.com/kojiishi/monitor-input-rs), `ddcutil`,
`m1ddc`, [KVMFlow](https://github.com/Kerw1n1209/KVMFlow) all do it well.
Use one of them if that is all you need.

What none of them can tell you is **whether your monitor will obey**. DDC/CI
has no acknowledgement. A monitor may accept a write, silently ignore it, or
expose only three of its five inputs — and the register readback does not
distinguish those cases. On real hardware the difference is stark:

| Display | Inputs advertised over DDC | Verdict |
|---|---|---|
| Philips 439P9H | DP-1, HDMI-1, HDMI-2, USB-C | trustworthy |
| Huawei MateView GT 34 | DP, HDMI-1, HDMI-2 — **USB-C missing** | three inputs only |

ddcatlas measures that difference instead of assuming it away.

## How it works

There is no hardcoded table of input values. Each unknown monitor is treated as
a black box and interrogated: propose an experiment, run it, gather evidence,
narrow the hypothesis. Evidence comes from three independent sources — register
readback, display topology changes, and (optionally) a camera frame judged
locally.

The operator's own eyes are the first sensor, so the question is shown on a
panel pinned to a display that is **not** being switched, and answered in three
states — dark, another machine, unchanged — rather than a yes/no. See
[docs/probe-panel.md](docs/probe-panel.md).

Every write is preceded by a check that a rollback path exists. If the control
channel drops mid-experiment, a watchdog restores the previous source.

What was learned is stored in two places, because two different kinds of fact
are involved: a **capability profile** (which input values this monitor model
accepts) is shared and contributed upstream, while a **binding** (which port the
other machine is plugged into on your desk) stays local and never leaves the
machine. Swapping a monitor only touches the first; moving a cable only touches
the second. See [docs/adaptation.md](docs/adaptation.md).

## Install

<!-- TODO: fill in once M0 is tagged -->
```bash
# cargo install ddcatlas
# winget install ddcatlas
# brew install ddcatlas
```

From source, to see the interaction before any hardware is involved:

```bash
cargo run
```

Keys `Y` / `D` / `N` answer the experiment, `Enter` advances, `Esc` aborts and
restores the previous source.

## Quick start

<!-- TODO: fill in once M0 is tagged -->
```bash
ddcatlas detect             # every attached display: identity, cache status
ddcatlas adapt              # after swapping hardware: reuse, verify, probe only what is new
ddcatlas probe --dry-run    # read only, no writes, shows the plan
ddcatlas probe              # measure and save a capability profile
ddcatlas set HDMI-1         # switch, using only values proven on this display
ddcatlas rescue             # force the source back when the screen went dark
```

## Tested displays

Every row comes from a measurement on physical hardware. Contributor credit in
the last column.

| Vendor | Model | Controllable inputs | Control channel | Tested by |
|---|---|---|---|---|
| Philips | 439P9H | DP-1, HDMI-1, HDMI-2, USB-C | reachable after switch | @<!-- TODO --> |
| Huawei | MateView GT 34 | DP, HDMI-1, HDMI-2 | reachable after switch | @<!-- TODO --> |

Adding yours takes one command:

```bash
ddcatlas probe --report > report.txt   # attach this to the pull request
ddcatlas probe --share                  # writes profiles/<vendor>-<model>.toml
```

## Safety

- `--dry-run` never writes a register
- every write has a rollback path, verified before the write
- `rescue` works even when the active input no longer shows this machine
- telemetry is off by default; when enabled it reports only vendor id, model,
  product code and probe results. EDID serial numbers are never read

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Profiles are the most useful
contribution; every commit needs `git commit -s`.

## License

MIT — see [LICENSE](LICENSE). Third-party components are listed in
THIRD-PARTY.md, generated at release time.

## Trademarks

DDC/CI, DisplayPort and Display Data Channel are trademarks of VESA.
HDMI is a trademark of HDMI Licensing Administrator, Inc.
USB and USB Type-C are trademarks of USB Implementers Forum.
All monitor manufacturer and model names are the property of their respective
owners.

This project is not affiliated with, endorsed by, or certified by VESA, HDMI LA,
USB-IF, or any monitor manufacturer. Model names appear only to describe
hardware that has been tested, reported as "tested on", never as an endorsement
or certification claim.
