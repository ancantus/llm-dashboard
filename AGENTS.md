# Agent instructions

## Tests

- Keep tests in a separate file from implementation code. Declare `#[cfg(test)] mod tests;` in the implementation file and put the test cases in a `tests.rs` file next to it.
- Examples are `src/metrics/tests.rs` and `src/logging/tests.rs`.
- Do not add an inline `#[cfg(test)] mod tests { ... }` block to an implementation file. This rule exists because inline test modules keep being dropped into implementation files by mistake.

## Checks

Run these before committing:

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
```
