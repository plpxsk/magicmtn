# Contributing to MagicMtn

Start with the [local quickstart](docs/local-server.md) for a user workflow and the [Bazel guide](docs/bazel.md) for reusable engine and contract targets.

To install the CLI, follow [Install from source](README.md#install-from-source). To build a provider outside this checkout, follow the [standalone provider example](https://github.com/useMagicMtn/provider-sdk/tree/main/examples/minimal-provider).

## Provider SDK

Develop the Rust provider interfaces, framework, and example in [provider-sdk](https://github.com/useMagicMtn/provider-sdk). MagicMtn owns the harness contracts in `core/contracts` and the canonical image lock in `core/data`.

To upgrade the SDK, set both SDK dependencies in the workspace `Cargo.toml` to the same full commit SHA. Run `cargo check --workspace` and `CARGO_BAZEL_REPIN=1 bazel test //...`, then review both lockfiles. To build Registry packages, check out the same revision in `../provider-sdk` alongside the provider repositories.

## Build and test

Install Rust 1.100.0 and Bazelisk. Run these checks from the repository root.

```sh
cargo check --workspace --all-targets --locked
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
bazel test //...
```

Cargo uses a three-day cooldown when selecting newly published dependency versions.

The [coverage workflow](.github/workflows/coverage.yml) runs the Rust workspace tests and uploads an LCOV report to [Codecov](https://app.codecov.io/gh/useMagicMtn/magicmtn). The coverage job provisions PostgreSQL 16 and runs database integration tests, CLI file transfers, workspace commands, terminal streaming, shell setup, and uninstall fixtures under LLVM instrumentation. To generate the same report locally, start PostgreSQL and set `DATABASE_URL` to a test server where your role can create databases. Each integration test creates and migrates its own database. Install Fish, Caddy, OpenSSL, and the Python packages in `runtime/requirements.txt`, then run:

```sh
rustup component add llvm-tools-preview
cargo install cargo-llvm-cov --version 0.9.2 --locked
scripts/test-coverage.sh
```

For changes to the Pi extension, use Node.js 24 and run `npm ci --prefix interfaces/pi --ignore-scripts` followed by `npm --prefix interfaces/pi test`. For runtime changes, install `runtime/requirements.txt` into a Python 3.13 virtual environment and run `python -m unittest discover -s runtime/tests`. The [runtime CI workflow](.github/workflows/sandbox-runtime.yml) shows how to exercise the real Pi and OpenCode binaries.

The [quality workflow](.github/workflows/quality.yml) also runs `npm --prefix runtime test`, `npm --prefix documentation test`, and the documentation build after installing their locked dependencies with `npm ci --prefix DIRECTORY --ignore-scripts`. The [security workflow](.github/workflows/security.yml) reviews dependency changes in pull requests for high and critical advisories and scans repository history for secrets with redacted output. Secret scanning also runs weekly.

## Web dashboard

The `web-ui` crate owns the dashboard shell, embedded assets, and shared page templates. To extend the dashboard in another Axum host, merge `magicmtn_web_ui::assets()` into its router and add the crate's `templates` directory after the host's templates in `askama.toml`. Extend `shared/shell.html` from the host's `base.html` to supply navigation entries, styles, or scripts. Shared pages use the host's layout and render data supplied by its authenticated handlers. Run `cargo test -p magicmtn-cli --test mode_exclusion` to exercise both listeners through the CLI.

## Submit a change

Open a pull request that describes the user-visible behavior and checks you ran. Keep changes focused and update documentation when behavior changes. Sign commits with your GPG key. Contributions to MagicMtn are licensed under the [Apache License 2.0](LICENSE).

Report vulnerabilities using the private channel in [SECURITY.md](SECURITY.md).
