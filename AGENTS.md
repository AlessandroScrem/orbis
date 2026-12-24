\# Project Rules (Rust)



\## Build \& Verification

\- Before finishing any change, always run `cargo check` and `cargo test` to verify the code compiles without errors or warnings.

\- Use `cargo clippy -- -D warnings` to check idiomatic code quality.



\## Rust Conventions

\- Avoid `.unwrap()` and `.expect()` in production code: propagate errors using `Result<T, E>` and the `?` operator.

\- Prefer explicit, idiomatic types; avoid unnecessary clones (`.clone()`) when a reference (`\&T`) is sufficient.

\- Document public (`pub`) structs, enums, and functions with `///` doc comments.



\## Workflow

\- Edit only the files strictly necessary for the request.

\- Do not add new dependencies to `Cargo.toml` without asking for confirmation first.



