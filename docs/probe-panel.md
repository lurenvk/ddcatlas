# Probe panel: why the interaction is a window, not a prompt

Probing needs a human sensor: the operator looks at the target display and
reports what changed. The obvious way to collect that report is a terminal
prompt, and it is the wrong way. This document defines the panel, its
constraints, and the one design decision that carries most of its value.

## The channel problem

The target display is being switched while the operator answers. The terminal
that prints the question may be sitting on that same display — so at the exact
moment the question matters, the question is invisible. The operator is left
looking at a black screen, tabbing blindly, and guessing which window has focus.

> The interaction channel and the observation channel must not be the same
> channel that the experiment can disconnect.

That single sentence drives everything below. A panel pinned to a display that
never switches is not decoration; it is what makes the measurement possible at
all.

## Three outcomes, not a yes/no

Every question returns one of three states, and they are semantically distinct:

| Answer | Meaning | What it proves |
|---|---|---|
| Black / no signal | the write changed the source | the value is a **live, currently empty** input |
| Another computer's desktop | the write changed the source | the value is the **handoff target**, stop probing |
| Still this desktop | the write changed nothing | the value was **silently ignored** or the register is read-only |

A yes/no question collapses the second and third cases into "black" and
"no change" respectively, and that collapse produces wrong profiles. It happened
during this project's first calibration: writing `17` returned a clean readback
of `17`, and only the visible picture distinguished "valid empty input" from
"this is the port the other machine is on". Binary answers cannot represent
that, and no amount of readback parsing recovers it.

The panel therefore never asks "did it switch?". It asks **what is on the screen
right now**, with the three possible observations as the three buttons.

## Hard constraints

| Constraint | Reason | Failure if skipped |
|---|---|---|
| Panel is pinned to a **safe display** | the target display may go dark mid-experiment | operator answers blind, profile is fiction |
| Panel re-centers on `display change` | switching sends the display topology through a reshuffle | window drifts off-screen or onto the switching display |
| Answers arrive via **global hotkeys** | operator may be full-screen elsewhere, and focus is not guaranteed | keys go to the wrong window, or nowhere |
| Every question shows the **readback value** | "I wrote it, it read back fine, nothing happened" must be visible, not inferred | operator trusts a write that never took effect |
| Timeout counts as **no change** and rolls back | a watcher must work when the operator has walked away | channel stuck on a dark input indefinitely |
| Abort is always one key away, and restores | curiosity during a failed run is normal | operator experiments manually and loses the source |

The safe display is chosen once, by the operator, and remembered by identity —
not by index, for the same reason profiles are not keyed by index.

## A panel, not a wizard

It is tempting to build a linear step-by-step assistant. Resist it. A wizard
promises that following it produces a result; this is a measurement, and
measurements fail, repeat, and get abandoned halfway.

The panel therefore behaves like a lab bench: one experiment visible at a time,
the evidence that produced it in view, the ability to re-run one step, and the
ability to stop with a partial result that is clearly marked partial. A partial
profile labelled as partial is useful. A wizard that dies at step 3 of 5 leaves
nothing.

## The panel is a sensor, not a decision maker

The panel collects observations. It does not infer capability, choose the next
value, or edit the profile. It writes each answer to an append-only probe log
with the value written, the readback, and a timestamp; the deterministic engine
reads that log and decides.

This split is what makes `probe --report` trustworthy: the report is a
transcript of measurements, not a summary of conclusions. It is also what makes
the eventual vision-based path a drop-in replacement — swap the sensor, keep the
engine.

## Implementation

| Piece | Choice | Why |
|---|---|---|
| Probe panel | **egui**, separate process | a rescue tool must not depend on a webview runtime being installed; also starts in milliseconds and ships as one binary |
| Resident tray | **Tauri 2** | long-running, deserves real styling; startup cost is paid once |
| Hotkey capture | OS-level registration while the panel is modal | window focus is not reliable during a topology change |
| Vision path (M2) | local frame capture, judged locally | replaces the human sensor without changing the engine |

The panel is deliberately plain. Its job is to get a truthful answer out of a
stranger's hardware, and every pixel of styling is a pixel not spent on making
the question unambiguous.

## Degraded mode: no safe display

If a machine has only one display and that display is the one being switched,
there is nowhere safe to pin a panel. Two options, in order of preference:

1. Serve the panel over HTTP on the local network and open it on a phone. The
   phone is not connected to the display under test, so it cannot be switched
   away. This is strictly better than any on-screen panel and should probably
   not be limited to the degraded case.
2. Encode state in audio — distinct tones for question-ready, answered, and
   rollback — with everything else driven from hotkeys.

Audio alone is a last resort. It is included because pretending the case cannot
happen is how tools strand users on a black screen.
