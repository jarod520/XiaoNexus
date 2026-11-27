# Rust runtime (experimental)

This workspace is an in-progress port of the Go Agent and Supervisor. It is not a device-installable build yet.

- `xiaonexus-protocol`: shared, tested HTTP request contract.
- `xiaonexus-agent`: placeholder until the complete Agent behavior is ported.
- `xiaonexus-supervisor`: placeholder until the complete Supervisor state machine is ported.

Do not deploy either placeholder. Exit code 78 is intentional. The official Frida 16.6.6 ARM injector and existing Hook JavaScript remain external, unchanged runtime assets.

Run tests from this directory with `cargo test --workspace`.
