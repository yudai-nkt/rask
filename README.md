# rask

A task runner configured in [KDL](https://kdl.dev), for humans and coding agents.

## Feature highlights

- **Readable task definitions.** Tasks are written in KDL, so a `rask.kdl` reads like a
  list of the commands it runs.
- **Flexible through flags, options and args.** A task declares its inputs, and they
  switch and fill in the words of its commands.
- **Interactive when you forget.** Run `rask` alone in a terminal to pick a task from a
  list; it asks for any input the task needs.
- **Mistakes caught before running.** `rask doctor` reports every mistake in `rask.kdl`
  at once, each with its place in the file.
- **Tuned for coding agents.** Outside a terminal, rask never prompts: it prints the task
  list as JSON and fails at once on a missing input.

## Example

Save this as `rask.kdl` at the root of a project:

```kdl
task fmt desc="format Rust code" {
  flag check desc="only check formatting; do not write"

  run "cargo fmt" {
    arg "--check" if=check
  }
}
```

Then run the task, with or without the flag:

```console
$ rask fmt          # runs: cargo fmt
$ rask fmt --check  # runs: cargo fmt --check
```

## Installation

You can install rask from crates.io. The crate is named `rask-cli`, and the binary it
installs is `rask`.

```sh
cargo install rask-cli
```

Prebuilt binaries for Linux (x86_64, aarch64) and macOS (Apple Silicon, Intel) are also
available on [GitHub Releases](https://github.com/yudai-nkt/rask/releases).
[cargo-binstall](https://github.com/cargo-bins/cargo-binstall) installs one of them for you:

```sh
cargo binstall rask-cli
```

## Documentation

Documentation is available at https://yudai-nkt.github.io/rask.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option.

## FAQ

> Why yet another task runner?

I happened to find the KDL format and thought it models task definitions better than
YAML or TOML do. I started rask as a PoC to exploit the capability of KDL, but I liked it
enough that it became my daily driver.

> Frequently asked? Nobody cares about your dime-a-dozen task runner.

You took a look at least. Thanks!
