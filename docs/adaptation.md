# Adapting to a new display

The question every user asks on day two: *I swapped my monitor. Do I have to
probe again?*

Usually no. Re-probing is the fallback, not the first move. This document
defines how ddcatlas decides, and why the decision needs two separate stores.

## The core split: capability vs. wiring

Two different facts get confused in every tool that hardcodes input values:

| Fact | Whose is it | Changes when | Shared? |
|---|---|---|---|
| `15` is DisplayPort, `17` is HDMI-1, USB-C is not controllable | **the display model** | you buy a different display | yes — one profile serves everyone |
| *this* monitor's HDMI-2 is where the Mac is plugged in | **your desk** | you move a cable | no — local only, never uploaded |

Conflating them is why `ddcatlas set 2 15` breaks the day you add a dock. The
capability belongs in a shared profile keyed by display identity; the wiring
belongs in a local binding keyed by that specific unit and its output path.

## Identity, in layers

No single key identifies a display well enough on its own. Each layer answers a
different question, and each can fail independently:

| Layer | Key | What it identifies | Known failure |
|---|---|---|---|
| L0 | `mfg_id + product_code` | the model | shared across a whole product family |
| L1 | `+ edid_sha256` | the model **and** firmware revision | changes after a firmware update |
| L2 | `+ serial` | this physical unit | absent or duplicated on cheap panels |
| L3 | `gpu path + connector` | this port on this machine | changes when you move the cable |

Resolution walks down, never up. L2 and L3 are local-only; only L0/L1 ever leave
the machine.

`serial` is deliberately excluded from anything shared. It is a per-device
identifier and treating it as publishable data is a privacy problem, not a
technicality.

## Resolution order

```
detect display
  │
  ├─ L1 hit (same model + same firmware)  → exact profile, 0 probing
  ├─ L0 hit (same model, firmware differs) → profile as prior, verify the
  │                                          values you are about to use
  ├─ L0 miss, but user asked for one port  → targeted probe, one hypothesis
  └─ L0 miss, no target                    → full probe, high-probability first
```

The third branch matters more than it looks. If someone plugs in an unknown
panel and says "switch to USB-C", sweeping 17 values wastes half a minute. The
probe runs a ranked hypothesis list (`15, 17, 18, 27, 19, …`) and stops at the
first value the display accepts.

How the operator reports what they see during a probe is defined separately, in
[probe-panel.md](probe-panel.md).

## What each swap costs

| Swap | What changed | Path | Cost |
|---|---|---|---|
| Same panel, different port on the GPU | L3 only | rebind, reuse profile | < 1 s, zero writes |
| Different model already in the library | L1 or L0 | exact profile, silent | ~2 s |
| Same model, newer firmware | L0 hit, L1 miss | prior profile + verify 2–3 values | 3–6 s |
| Different model, unknown | L0 miss | full probe | 8–25 s |
| Same model, second unit on the desk | L1 hit, L2 differs | own binding, shared profile | < 1 s |

Reusing a profile is not the same as trusting it. Before any write, the values
about to be used are re-read once. A profile is a hypothesis about hardware that
may have been manufactured two years ago; a 50 ms readback is cheap insurance
against a renamed input.

## Verification costs less than probing

This is the whole reason adaptation can be fast. Confirming a known value means
**reading** register `0x60` — no write, no source change, no black screen, about
50 ms. Establishing an unknown value means **writing** it and watching what the
screen does, which risks losing the channel.

So the fast path never writes. It reads four values, compares them to the
profile, and reports a match. Only a mismatch escalates to a probe.

## Invalidating a profile

A cached profile is discarded, not patched, when:

- L0 identity differs (different model)
- the profile's `verified_at` is older than the tool's schema version, once
- a re-read contradicts a stored value twice in a row

The last rule exists because a single contradictory read is usually a transient
DDC failure, not a wrong profile. Two consecutive contradictions are a changed
display.

## Interfaces

```
ddcatlas detect              # every attached display: identity, cache status
ddcatlas adapt               # resolve, reuse what is cached, probe only what is not
ddcatlas adapt --for usbc    # targeted: only establish the port I care about
ddcatlas bind WIN=dp MAC=hdmi-2   # record desk wiring, no probing
```

`adapt` is the only command a normal user needs after a hardware change. It is
also safe to run speculatively: on a fully cached display it performs no writes.

## Safety on unknown hardware

Adaptation runs against a display whose DDC reliability is, by definition,
unknown. Before the first write `adapt` establishes and prints a rollback path,
and arms a watchdog that restores the previous source if the control channel
drops. If no rollback path can be established, `adapt` refuses to write and says
so, rather than proceeding optimistically.

The physical fallback always exists and is always mentioned: the input button on
the monitor. Software that pretends otherwise is lying to its user.

## Appendix: the two files

A shared profile is identified by hardware, never by a path on someone's disk:

```toml
# profiles/philips-439p9h.toml — contributed, reviewed, redistributed
schema = 1

[identity]
mfg_id       = "PHL"
product_code = "0x0A1F"
model        = "439P9H"
edid_sha256  = "9f2c…"        # model + firmware revision

[control]
input_max_field         = 8206   # 0x60 max value; a rough confidence indicator
reachable_when_inactive = true   # DDC answers after the source has been switched away
verified_at             = "2026-11-28"

[inputs]                          # only values a display actually accepted
15 = { port = "dp",   label = "DP-1" }
17 = { port = "hdmi", label = "HDMI-1" }
18 = { port = "hdmi", label = "HDMI-2" }
27 = { port = "usbc", label = "USB-C" }

[rejected]                        # more informative than the accepted list
19 = "accepted write, readback unchanged"
16 = "accepted write, readback unchanged"
```

A local binding never enters the repository, and never contains a model name it
needs to look up later — only the wiring:

```toml
# %APPDATA%/ddcatlas/bindings.toml — local, never uploaded
schema = 1

[[bind]]
serial      = "UK0342…"        # this unit, local only
edid_sha256 = "9f2c…"          # which profile to reuse
output      = "gpu0/dp-2"      # connector path, not an enumeration index
host        = "win-main"
role        = { win = 15, mac = 18 }
last_seen   = "2026-12-12T22:20:00+08:00"
```

Note what the binding does *not* repeat: the accepted-value table. It points at
a profile by hash and stores only which value this desk uses for which role. A
new binding is therefore valid even when the profile behind it is updated.

