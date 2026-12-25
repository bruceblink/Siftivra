# VNext V1: explicit-source Feed vertical slice

Baseline: `08224deeff12a51ee028ba9f5d123c44a2afcb7b`; [V0 ADR and V1 entry](../../docs/06-vnext-v0-acceptance-and-identity-adr.md), [LatestNews contract](../../docs/latestnews-contract.md), [LP-T01/02](../../docs/acceptance-criteria.md).
The pinned LatestNews contract baseline is `de296df70c427be159539793e03f533a9208a96a`.

## Boundaries and actual data flow

This is an independent, reusable workspace crate. No existing application imports it. Domain and application modules contain no transport, database, Rune, filesystem, timer or background task calls. The `latestnews` adapter reuses the existing request builder, validated DTO, echo validator, canonical source aliases and timestamp normalizer. Domain identity is the actual V0 `CanonicalArticleUrl` / `ArticleIdentity` type, not a second URL implementation. The crate references the existing API crate to reuse those boundaries; it does not start any transport. The integration tests use the existing in-memory `FixtureTransport` only.

- `explicit_scope` binds a canonical endpoint, caller-owned node/account/profile/namespace, explicit source IDs, canonical time filter and effective limit. Node ID is not an authentication assertion. This is not a network-admission policy. The adapter accepts one explicit-source batch (maximum 100 sources, 30 returned observations per source per pinned DTO, 3,000 total); column/type expansion and multi-batch selection are deliberately outside this slice. The shared request builder validates inputs and echo semantics. Early time filters retain their canonical date-string wire encoding rather than being reinterpreted as seconds.
- The model issues a process-unique checked ticket, binds it to this scope, and keeps one active request. It fences results with the actual transport request ID and active ticket; late, duplicate, cross-instance and closed-scope results cannot change the view. No cancellation of actual IO is claimed.
- The adapter gives each observation the original URL, typed remote ID (string/number not conflated), canonical URL, title, source ID/quality, source update time, publication time and batch observation time when parseable. Unknown time is not fabricated. The snapshot carries its scope; no real user or license information is inferred from the fixture.
- The domain merges observations by V0 URL identity, refuses a digest match with a different canonical URL, preserves all observations and chooses the latest known publication time as representative, with deterministic tie-breaks. The article order is descending known publication time, then stable article identity; unknown times sort last. Source/row permutations cannot change the result. A remote ID is never a reading or merge key.
- A full validated result replaces the snapshot; legitimate empty clears the feed. Ordinary cache results are labelled cached. Partial, stale/degraded cache, invalid URL/contract, HTTP failure or transport failure are distinct outcomes and never replace an existing complete snapshot. Omitted sources require source-specific diagnosis. With no prior complete snapshot, these outcomes do not invent an empty feed. The model retains only the active scope, deliberately dropping its single in-memory snapshot when scope changes. Free-form remote errors and raw URLs do not appear in debug output for domain observations.
- View position holds article identity and logical within-row offset, tied to an accepted snapshot ID. Existing selection and anchor survive same-scope replacement when their identities remain; removed items clear the corresponding position, and stale position commands are rejected. Renderer pixel behavior is not tested here.

## Reproducible synthetic evidence

Fixture `tests/fixtures/explicit-feed.json` SHA-256 `246020a4fd51f6bec064fa2bd6dc726870cc003dc561680cd08130565a6c1102`: two sources, six observations, four article identities. The same remote ID appears with different URLs. Distinct IDs, URL variants, numeric vs string IDs and equivalent date encodings are deliberately included.

Run from the repository root with pinned Rust 1.100.1:

```sh
cargo fmt --all -- --check
cargo clippy -p siftivra-vnext-feed --all-targets --locked -- -D warnings
cargo test -p siftivra-vnext-feed --locked
```

Local Linux candidate evidence (Rust 1.100.1): 2 domain unit tests (forced digest collision and capacity) and 15 integration tests passed. The final binaries passed another 100 default-parallel rounds (1,700 test executions). Workspace strict Clippy and formatting passed. Full local workspace execution initially could not link `-lacl` because the dev linker name was absent. A temporary local linker alias to the installed genuine `libacl.so.1` enabled the tests without changing repository or system configuration. All non-storage test targets passed; the existing storage target had 76 passed and 53 failed (including `OutboxAclCheckFailed`). Running the same storage tests against the exact baseline source, with the same local ACL library, reproduced the identical 53 failure names, zero candidate-only failures. This is not full Linux/native acceptance; the hosted workflow with its declared ACL development package remains required. No test was skipped or weakened.

The ordinary Core quality workflow discovers the crate as a workspace member. Existing desktop workspace manifest and lock, service, storage, dependency versions and CI configuration are unchanged; the root lock adds only this package entry.

This is an LP-T01/02 subset, not completed V1 or product/production acceptance. Remaining V1 work: selector/multi-batch and search scope, actual Rune version baseline with RoamSend and Rune Components, native Feed/detail, view anchor and close-window lifecycle, actual root/desktop/platform CI, and separately authorized low-frequency LatestNews read-only integration. V2 user storage/receipt/crypto and migration remain outside scope.
