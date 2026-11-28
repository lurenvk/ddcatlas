# Contributing

Two hard rules here. Both exist so the project stays legally clean and its
data stays trustworthy.

## 1. Sign off every commit (DCO)

Every commit must carry a `Signed-off-by` line certifying you wrote it or have
the right to submit it:

```bash
git commit -s -m "probe: handle silent VCP ignore"
```

No CLA, no paperwork. `git commit -s` is the whole process.

## 2. Clean room: behaviour, not implementation

The DDC/CI ecosystem contains GPL-licensed code (`ddcutil` and others). Do not
read, copy, adapt or paraphrase it, and do not submit patches derived from it.

Allowed sources of truth:

- The VESA MCCS specification (feature code numbers are facts)
- Your own measurements on real hardware
- The observable behaviour of other tools, as seen from the outside

Not allowed:

- Reading a GPL/AGPL implementation and then writing our version of it
- Copying code snippets from issues, gists or blog posts without a compatible
  license
- Vendoring third-party source into this repository

CI runs `cargo deny check licenses`; GPL, AGPL, LGPL, SSPL and BUSL are
rejected outright. If a dependency you need is on the deny list, find another
one or implement the FFI layer directly against the OS API.

## 3. Contributing a capability profile

Profiles are the most valuable thing you can contribute. Requirements:

- Produce it with `ddcatlas probe`, never by hand-editing values
- It must come from real hardware you have physical access to
- Attach the `ddcatlas probe --report` output to the pull request
- Strip identifiers: no EDID serial number, no host name, no user name, no
  paths. `probe` drops these at collection time — do not add them back
- One device per pull request, named `<vendor>-<model>.toml`

A maintainer may ask for a second run to confirm a value that was only
accepted once. Silent rejection by the monitor is the normal failure mode and
it is easy to misread, so single-shot evidence is not enough for a new claim.

## 4. Code style

- `cargo fmt` and `cargo clippy -- -D warnings` must pass
- Hardware writes go through the guarded executor only. A raw VCP write from
  application code will be rejected in review
- Every new write path needs a rollback path and a test that proves the
  rollback fires when the display stops responding
