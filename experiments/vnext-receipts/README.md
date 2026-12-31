# V0 independent SQLite transaction and operation receipt experiment

Base: Siftivra main `9d559907207f6f87898106969bb814e8d6ada54f` (VNext identity PR #14). Design: [VNext product and architecture](https://github.com/bruceblink/Siftivra/blob/0fa31e61934c8942e7d90085a3c8c5e7be59c26a/docs/05-vnext-product-and-architecture.md).

## Question

Can one local user database atomically commit a reading decision and its operation receipt, and settle an unknown acknowledgement after process restart, without a second persistent Outbox?

This is an isolated test-only Cargo workspace. It reuses the actual VNext `CanonicalArticleUrl`, `ArticleIdentity`, `ReaderDecisions` and `ReadingDecision` definitions, not the old reading store. It has no executable product entry point, no database adapter dependency from the app, no network calls, no user configuration, and no access to real profiles. It uses bundled SQLite, not the current SQLCipher adapter. The current application and both existing databases remain unchanged.

## Contract tested

- Explicit scope is five independent synthetic UUID components: endpoint, node, account, profile, source namespace. Equal article identities in different scopes do not share user state. Article keys retain typed URL version and 32-byte digest; canonical URL is independently compared before a hit is trusted. The scope encoding is fixture-only, not a decision about production identity discovery.
- One immediate transaction inserts the canonical article if necessary, advances the explicit expected revision, applies one Set/Unset decision, and inserts its operation receipt. Four reading decisions remain independent. Revisions and times must fit SQLite's signed integer domain. A stale revision or a conflicting UUID is rejected before acknowledgement.
- An operation UUID is unique across scopes. A repeat must match the scope, versioned URL, exact decision payload, and expected revision. An exact repeat returns the original committed revision without reapplying the decision, even after newer operations. Receipt lookup by ID exists only for test reconciliation; a production query must enforce an authenticated scope and equivalent operation contract.
- SQLite WAL, synchronous FULL, foreign keys, explicit immediate transaction and zero lock-wait budget are verified. The transaction either contains the state and receipt together or neither. A failed COMMIT or lost acknowledgement is classified unknown. No successful durable acknowledgement is produced until COMMIT returns success. A fresh connection can find the existing receipt or retry the original command. Uncommitted work is not promised to survive and must remain visibly unsaved in a later application implementation.
- A fresh test store requires exclusive file creation. Existing files are not initialized or migrated; reopening checks the experimental application and schema markers before configuration changes. These markers are not a production security or migration mechanism.

## Run

From the repository root, with the project's pinned Rust toolchain:

```sh
cargo fmt --manifest-path experiments/vnext-receipts/Cargo.toml -- --check
cargo clippy --manifest-path experiments/vnext-receipts/Cargo.toml --all-targets --locked -- -D warnings
cargo test --manifest-path experiments/vnext-receipts/Cargo.toml --locked -- --nocapture
```

The Core quality workflow runs the same locked tests; path filtering includes only this experiment's manifest, lockfile and source, not this README. The root and desktop dependency locks are unchanged.

## Evidence and boundaries

Local Linux validation with Rust 1.100.1, rusqlite 0.44.0 and bundled SQLite 3.55.0:

- 16/16 harness tests passed, including the conditional child helper. Two parent tests start a separate process, wait for an atomic boundary marker, forcibly terminate it, wait for exit, and reopen the database. Before COMMIT neither state nor receipt survives; after COMMIT before acknowledgement both survive and replay returns the same receipt. These are actual process-termination observations, not a model of power loss.
- Actual SQLite writer contention, a bounded synthetic `max_page_count` returning SQLITE_FULL, receipt INSERT rejection, and a deferred foreign key failure at actual COMMIT were exercised. Restoring the synthetic page budget permits an exact retry. No real filesystem fill or broad permission modification is performed.
- Injected rollback, lost acknowledgement, original receipt replay after newer operations, different UUID payload rejection, stale revision rejection, all five scope dimensions, forced digest collision, invalid integer values, and synthetic legacy/cache independence were checked. The old test database's bytes and deliberately corrupt cache bytes remain unchanged.
- The 16-case suite passed 100 full default-parallel repetitions, including 200 parent-controlled child terminations; the existing core tests passed 68/68 and the previous Python identity experiment passed 4/4. The test-only module contains no production read/write API. No automatic retries, multi-process production writers, user-visible save indicators, real OS power-loss guarantees, disk/FS fault injection beyond SQLite page limits, profile permissions, encryption/key management, storage schema upgrades, sync, or actual data migration have been accepted. Receipt retention, export, transaction ownership by a bounded background task, and platform lifecycle need separate design and evidence. WAL/FULL does not replace these requirements.

Conclusion: the tested single-database transaction is sufficient for the exercised local atomic state/receipt and acknowledgement-loss cases. It does not establish that unsaved memory work survives crashes or that an unavailable user database can acknowledge writes. Do not introduce a second durable Outbox solely for these cases; revisit if a distinct, demonstrated product requirement requires it.
