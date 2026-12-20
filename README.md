# rask

A task runner configured in [KDL](https://kdl.dev), for humans and coding agents.

Documentation: <https://yudai-nkt.github.io/rask/>

```kdl
task fmt desc="format Rust code" {
  flag check desc="only check formatting; do not write"

  run "cargo fmt" {
    opt "--check" if=check
  }
}
```

```console
$ rask fmt --check
$ rask --dry-run fmt --check
cargo fmt --check
```

Run `rask` with no arguments to pick a task interactively; in a non-interactive
context it prints the task list as JSON on stderr.

Tasks can be grouped under a shared first word, and tasks can call other tasks:

```kdl
group fmt desc="formatters" {
  task rust { run "cargo fmt" }
  task sh { run "shfmt -w ." }
}

task check {
  call fmt.rust
  call fmt.sh
}
```

```console
$ rask fmt rust
$ rask check
```

## Install

- `cargo install rask-cli` (the binary is named `rask`)
- Prebuilt binaries for Linux (x86_64, aarch64) and macOS (Apple Silicon, Intel) on
  [GitHub Releases](https://github.com/yudai-nkt/rask/releases)

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option.
