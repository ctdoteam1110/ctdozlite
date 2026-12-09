# Scheduler release retry benchmark

Measured offline on 2026-12-07 (Asia/Saigon). When a claimed message cannot be
released after an account switch, the new queue restores it on a later tick.
All 200 injected failures recovered after the database accepted writes again;
the previous implementation left all 200 messages in `sending`.
The final retry pass also yields immediately on write locks and limits the number
of database attempts before active-account polling resumes.

## Environment and dataset

- Windows 11 Pro, version 10.0.26300, x86_64; NTFS local filesystem.
- AMD Ryzen 9 8945HX, 16 cores / 32 logical processors; 15.3 GiB physical RAM.
- Rust 1.100.0 (`0ef1bc386`, 2026-11-09), bundled SQLite 3.46.0.
- Standalone harness compiled with `rustc -C opt-level=2`, using the application's
  cached debug dependency libraries. No Cargo build or network requests occurred.
- The three regular scenarios used six isolated synthetic SQLite files, one per
  scenario and variant. Each contained 100 future messages and one target message.
  The write-lock scenario used eight additional files across two trials per
  variant: each pair had 100 future messages plus two locked targets in one file,
  and 100 future messages plus one ready target in the other. No account credentials
  or user data were used. WAL mode matched the history store.
- Regular scenarios used 20 warmup iterations and 200 measured iterations per variant.
  Before/after order alternated each iteration. Samples were sequential; the Tokio
  runtime used two worker threads and a maximum of four blocking threads.
- This was a shared desktop; background workload was not controlled.
- The write-lock comparison used two measured trials per variant, without warmup,
  because the earlier queue waits five seconds per locked claim. Its two samples
  illustrate that wait; they do not characterize a latency distribution.

## Compared paths

**Before:** the production scheduler module from commit `e527b95`. A rejected
claim is released once; an update failure is not retained for a later tick.

**After:** the production scheduler module with `ScheduledClaimReleases`, original
row fingerprints, existing-database-only opens, and bounded release attempts. The harness
used the same queue clone and `spawn_blocking` boundary as the worker. Dispatch
identity symbols were inert stubs because these measurements exercise SQLite
polling/release paths, not network dispatch or account authentication.

The write-lock baseline is the retry queue from `18d3a86`: it has the same row
fingerprint protection but waits up to five seconds for every locked claim and
processes the entire queue before the active scheduler can proceed.

The measured scheduler source snapshot had SHA-256
`07fc3a0fe7d1566575864be2e4c19e7997f6b3bf4daf7f0b16ca34851d35feea`.
These are historical measurements of the retry queue, before the later
`expedite_scheduled_message` addition. That addition keeps the existing poller
as the sole sender and does not change the measured retry algorithm. The tables
below are not new measurements of the final PR snapshot.

## Results

All latency columns are milliseconds. Percentiles use the nearest-rank method.

| task | variant | iterations | min_ms | avg_ms | p50_ms | p95_ms | p99_ms |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: | ---: |
| idle_due_poll | before | 200 | 0.373500 | 0.497043 | 0.426000 | 0.672000 | 0.704100 |
| idle_due_poll | after | 200 | 0.380000 | 0.504718 | 0.426400 | 0.687200 | 0.773600 |
| release_one_unstarted_claim | before | 200 | 5.303500 | 8.735088 | 8.161500 | 11.873500 | 12.072100 |
| release_one_unstarted_claim | after | 200 | 3.506500 | 6.865782 | 6.370900 | 9.713400 | 10.115500 |
| failed_release_then_next_tick | before | 200 | 6.838000 | 9.747899 | 9.651700 | 12.196500 | 13.480300 |
| failed_release_then_next_tick | after | 200 | 6.710100 | 11.534239 | 11.368000 | 15.290700 | 16.406500 |

Write-lock comparison against the previous queue in `18d3a86` (two samples each):

| task | variant | iterations | min_ms | avg_ms | p50_ms | p95_ms | p99_ms |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: | ---: |
| two_locked_claims_then_ready_database | before_18d3a86 | 2 | 11197.053000 | 11213.577950 | 11197.053000 | 11230.102900 | 11230.102900 |
| two_locked_claims_then_ready_database | after | 2 | 5.463800 | 6.022900 | 5.463800 | 6.582000 | 6.582000 |

| Outcome | before | after |
| :--- | ---: | ---: |
| Successful release restored the target row to `pending` | 200 / 200 | 200 / 200 |
| Failed release restored the target row after writes recovered | 0 / 200 | 200 / 200 |

In both write-lock variants, the ready database's row was restored in 2 / 2
trials. The locked database's four claims stayed `sending` during the lock and
were restored after rollback in 4 / 4 cases. The final pass returned after
5.464–6.582 ms, while the earlier queue returned after 11.197–11.230 seconds.

The idle queue check introduced no material difference in this run. Successful
releases were faster here because the new connection explicitly applies
`synchronous=NORMAL`, while the old scheduler connection used SQLite's default
synchronous setting. This result is specific to this filesystem and build.

The failure scenario performs additional recovery work in the new implementation;
its median measured work increased by 1.716 ms while restoring the stranded row.

## Method and limits

1. `idle_due_poll`: query for due messages before the target's deadline. The new
   variant first checks that the release queue is empty, so it does not start a
   blocking task or open an extra database.
2. `release_one_unstarted_claim`: mark the target row `sending` outside the timed
   region. Measure the old direct release against queuing and processing the new
   targeted release in `spawn_blocking`. Verify the final state is `pending`.
3. `failed_release_then_next_tick`: install a SQLite trigger that raises `FAIL`
   for `sending` to `pending` updates. Measure the failed release, remove the
   trigger outside the timed region, then measure the next tick's work. The old
   path only queries due `pending` rows and leaves the target `sending`; the new
   path retries its retained claim and restores it to `pending`.

Database setup, resetting target state, trigger installation/removal, and final
state queries were excluded. The failure timing is the sum of its two timed
phases. The trigger scenario does not simulate prolonged locks or filesystem failure.

The separate write-lock scenario holds a real SQLite `BEGIN IMMEDIATE` transaction
over two queued claims in database A while database B has one releasable claim.
Both variants retain A's two claims and restore B's row, but the previous queue
waits on A once per claim before reaching B. The final pass attempts A once,
skips A's remaining claim for that pass, and proceeds to B. After rollback, both
retained A claims are verified to release successfully. Lock acquisition, setup,
and post-unlock recovery are excluded from that pass's timing.

## Retry-only busy-timeout exception

Deferred releases are best-effort work before active-account polling. Their
connections therefore use `busy_timeout=0`, a narrow exception to the general
five-second connection guideline. Ordinary store/scheduler operations keep their
existing timeout behavior. Every failed claim remains queued; a failure in one
database skips its remaining claims for that pass.

One pass attempts at most eight claims, counting successful, failed, and no-longer
applicable claims. The cursor advances past the last attempted claim and wraps on
the next pass, so persistent failures in the first databases cannot starve later
databases. The cursor is cleared when the queue empties. These bounds limit SQL
attempts and avoid deliberate lock waits; they are not a hard deadline for disk I/O.

The scheduler retains its two-second cadence. A queued release first runs on the
next tick, and another failed attempt waits for a later tick; these timer waits
are excluded from the latency table. This is a local storage microbenchmark, not
an end-to-end delivery or UI responsiveness measurement.

The scratch harness, compiler arguments, and raw CSV were kept in the working
chat's `work/scheduler-benchmark/` directory. Functional regression coverage is in
[`scheduled_account_download_regressions.rs`](../../tests/scheduled_account_download_regressions.rs).
