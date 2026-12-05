# minidb — build a database in Rust

`minidb` is the teaching crate for the **Build a Database in Rust** track. It is a cumulative crate:
one crate, nineteen stages, and an append-only public API. Stage N adds modules and signatures; it
never changes one from an earlier stage. Every public item carries a `// @stage NN` marker, and
`api/stage-NN.txt` lists the public surface through that stage.

The crate is not a general-purpose database. It is teaching code: one page format, a buffer pool
the lessons can inspect, a B+ tree, five join algorithms, a cost-based optimizer, 2PL and MVCC, WAL
and ARIES, and a small SQL front end. The capstone runs one query through every layer.

## Getting the code

```sh
git clone https://github.com/lerning-spot/minidb.git
cd minidb
```

Two kinds of refs are published:

| Ref | What it contains |
| --- | --- |
| tag `stage-NN` | The checkpoint after stage NN: stages 1…NN solved, tests and API snapshots through NN. `stage-19` is the finished crate. |
| branch `skeleton/stage-NN` | The learner's start for stage NN: stages before NN solved, stage NN and later still `todo!()`, tests through NN. |

Check out the finished stage or start a stage:

```sh
git checkout stage-07            # read the solved stage
git checkout skeleton/stage-07   # start stage 7
```

On a skeleton branch the stage's own test is red on `todo!()`:

```sh
cargo test --test stage_07_btree_lookup
```

Fill the stage's `todo!()` bodies until that test passes, then run everything:

```sh
cargo test
```

## Requirements

Rust 1.100.1, pinned in `rust-toolchain.toml`; CI installs the same version. The crate is std only:
it has no run-time dependencies, no threads, clocks or randomness. Concurrency lessons run fixed
interleavings through the `Scheduler` in `tests/common/mod.rs`.

## Stage map

| Stage | Lesson | Test | Adds |
| --- | --- | --- | --- |
| 1 | `dbms-records` | `stage_01_records` | encode and decode a typed tuple |
| 2 | `dbms-slotted-pages` | `stage_02_slotted_pages` | lay out a slotted page and keep RIDs stable under compaction |
| 3 | `dbms-heap-files` | `stage_03_heap_files` | read pages from disk, heap them, and record them in the catalog |
| 4 | `dbms-buffer-pool` | `stage_04_buffer_pool` | fetch pages into frames and unpin them safely |
| 5 | `dbms-eviction` | `stage_05_eviction` | add LRU and 2Q and choose a victim |
| 6 | `dbms-hash-index` | `stage_06_hash_index` | hash keys into bucket pages |
| 7 | `dbms-btree-lookup` | `stage_07_btree_lookup` | walk a B+ tree from root to leaf and follow the leaf chain |
| 8 | `dbms-btree-insert` | `stage_08_btree_insert` | insert into a B+ tree and split full nodes |
| 9 | `dbms-iterators` | `stage_09_iterators` | open, pull and close operators as iterators |
| 10 | `dbms-sort-aggregate` | `stage_10_sort_aggregate` | external-sort and hash-aggregate a stream |
| 11 | `dbms-joins` | `stage_11_joins` | join two inputs with five algorithms |
| 12 | `dbms-statistics` | `stage_12_statistics` | build table statistics and equi-depth histograms |
| 13 | `dbms-access-paths` | `stage_13_access_paths` | rewrite a logical plan and choose an access path |
| 14 | `dbms-join-order` | `stage_14_join_order` | cost plans and run the join-order dynamic program |
| 15 | `dbms-locking` | `stage_15_locking` | manage transactions, locks and deadlocks |
| 16 | `dbms-mvcc` | `stage_16_mvcc` | keep versions and read a consistent snapshot |
| 17 | `dbms-wal` | `stage_17_wal` | append and flush log records before page writes |
| 18 | `dbms-aries` | `stage_18_aries` | analyse, redo and undo with ARIES |
| 19 | `dbms-capstone` | `stage_19_capstone` | parse, bind, optimize and execute one SQL statement |

## Files

- `src/**` — the crate. Every public item is marked with its stage.
- `tests/common/mod.rs` — temporary directories, fixtures and the deterministic `Scheduler`.
- `tests/stage_01_records.rs` … `tests/stage_19_capstone.rs` — one file per stage.
- `api/stage-01.txt` … `api/stage-19.txt` — generated public API through each stage.
- `scripts/api_snapshot.py` — generate or check the API snapshots.
- `scripts/make_skeleton.py` — turn a solved tree into a learner skeleton.
- `stages.toml` — stage, lesson, test and skeleton-hint map.
- `.github/workflows/ci.yml` — the mirror CI.
- `LICENSE-MIT`, `LICENSE-APACHE` — the license texts.

## Credits and license

- **Curriculum reference:** [BuzzDB](https://github.com/jarulraj/buzzdb), Joy Arulraj's Apache-2.0
  C++17 teaching DBMS. BuzzDB is the reference for coverage and stage order, not code: `minidb` is
  original Rust, and no BuzzDB code, dataset or loader is copied. BuzzDB's own data is not reused.
- **Secondary cross-check:** CMU BusTub, for the canonical project order only. No BusTub code is
  copied.
- **License:** `minidb` is licensed MIT OR Apache-2.0. See `LICENSE-MIT` and `LICENSE-APACHE`.
