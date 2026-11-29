# DECISIONS.md — Recorded Engineering Decisions

_Each entry: the decision, the evidence it rests on, and what would
re-open it._

## D1 (2026-11-29, B11) — Memory management: process-per-run now;
## cycle collector deferred with a measured trigger

**Decision.** The native VM keeps plain `Rc<RefCell<…>>` reference
counting. Long-lived hosting (REPL, embedded interpreter, resident
server) is out of scope for the native distribution: the shipping form
is the `vak` CLI, which runs **one program per process**, and the OS
reclaims every byte at process exit. A tracing/cycle collector
(Bacon–Rajan style, no-dependency) is deferred, not abandoned.

**Evidence — the leak is real and measured.** Create-and-drop of a cyclic
closure (a function whose call graph closes over itself through the
module-env chain) leaks linearly under `Rc` because an `Rc` cycle can
never reach refcount zero:

| dropped cyclic closures | peak RSS (release VM) |
|---|---|
| 50,000  | 29 MB |
| 200,000 | 126 MB |

≈ 650 bytes per leaked cycle, ≈ 32 MB per 50 k iterations, strictly
linear. Harness: `/tmp`-style stress program
(`कर्म बनाओ` returning a self-referencing closure, 50 k/200 k iterations,
peak `VmRSS` sampled every 50 ms from `/proc/<pid>/status`). Non-cyclic
workloads show no growth: the B8 fixed-point chain (three 1.66 MB
compiles in one process, ~10⁸ interpreter ops) runs at a stable ~120 MB.

**Why defer the collector.** (1) The CLI cannot leak across runs — the
process boundary is the arena boundary. (2) A Bacon–Rajan pass costs a
traversal of every live heap object on a schedule; for the compiler
fixed point (the dominant native workload) that is pure overhead.
(3) Every deferred-cost decision should carry its trigger:

**Re-open when any of these happen:** a REPL or long-lived embedding
ships in `native/vakvm-rs`; a workload keeps the process alive across
many program runs; measured leak rate on a real workload exceeds
~100 MB/hour. The implementation plan at that point: seed the candidate
set from the local `Rc::strong_count` deltas of the
`FunctionRef.env`/`Instance`/`Module` edges, run the trial-deletion
pass on allocation-pressure checkpoints (every N allocations), and keep
`Value` untouched for non-heap kinds.

**What this decision does NOT mean.** It is not a claim that cycles are
collected. Programs that create unbounded live cyclic data still grow
unboundedly — that is correct behaviour for live data — and programs
that create-and-drop cycles in one long process leak until exit. B11's
acceptance criterion (bounded RSS for a cyclic stress program) therefore
remains OPEN in `project-memory/REMAINING_WORK.md` until the collector
lands.
