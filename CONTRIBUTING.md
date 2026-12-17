# Contributing

Thanks for looking at this. Before you start:

- The toolchain is pinned in `rust-toolchain.toml` (a dated nightly, because gpui needs it). `rustup` installs it automatically.
- Run `just ci` (or the steps in `justfile`) before you open a pull request. CI runs the same checks on Linux, macOS and Windows.
- Keep lint exceptions local and explain them with a `reason = "..."` on the `allow` attribute.

## AI-assisted contributions

This project was built with an AI coding agent under human direction. AI-assisted pull requests are welcome, but:

- Say so in the pull request (the template has a checkbox).
- A human must review and test the change. The agent does not merge its own work.
- Run the same checks as everyone else. A change that only passes because a test was disabled will be rejected.

See `PLAN.md` for the roadmap and what is intentionally out of scope.
