# XiaoNexus Rust Runtime Migration Audit

## Scope and invariants

This branch migrates the on-device Go runtime to Rust. The official Frida 16.6.6 ARM injector and `runtime/frida/lx04_nexus_gate.js` are immutable inputs for this effort. Preserve the existing loopback HTTP contract, Frida stdin/stdout command protocol, logcat event interpretation, routing/fail-open behavior, update-slot safety, admin behavior, and Xiaomi device behavior. Keep the Go implementation on `main` as the A/B baseline.

Target device: Xiaomi LX04, Android 8.1, ARMv7 (armeabi-v7a).

## Verified repository/build facts

- The repository uses git submodule `legacy/XiaoSeek`, pinned by `scripts/prepare-legacy-variants.py` to commit `5c05b9ad090f21265a440160345ed54d95e24783`.
- The submodule URL is `https://github.com/jarod360/xiaoai-deepseek-lx04.git`.
- `prepare-legacy-variants.py` copies the pinned submodule into disposable `.build/legacy-agent-src`, then overlays the maintained XiaoNexus sources.
- The script copies `runtime/device-agent/*` into `client/cmd/xiaonexus-agent`, and `runtime/device-supervisor/*` into `client/cmd/xiaonexus-supervisor`.
- It injects `runtime/auth/cached_sid.go` and `runtime/auth/xiaomi_cached_auth.go` into the legacy `miservice` and `xiaobot` packages, and applies a guarded cached-SID-only login patch to `miservice/account.go`.
- `scripts/build-variants.sh` currently tests Go agent, supervisor and miservice packages, then cross-compiles both executables with `GOOS=linux GOARCH=arm GOARM=7 CGO_ENABLED=0`.
- The release workflow currently runs only on `jarod360/XiaoNexus` main. This experimental branch must not publish or overwrite production releases.

## Runtime executables and boundaries

### Agent (current Go source: runtime/device-agent)

Files copied into the agent command: `main.go`, `admin.go`, `admin.html`, `admin_rules.go`, `admin_xiaomi.go`, `update.go`, `update_verify.go`.

Observed responsibilities:
- Loopback HTTP receiver at `127.0.0.1:18765`: authenticated `POST /v1/query`, `GET /v1/health`, authenticated voice-update endpoint.
- Random 32-byte bearer token persisted as 64 lowercase hex characters with owner-only permissions.
- Strict JSON validation, dialog de-duplication, bounded answer execution, cancellation/generation tracking.
- DeepSeek/OpenAI-compatible chat and bounded web search, answer policy and Chinese speech formatting.
- Xiaomi account/device binding, cached SID refresh without password fallback, MIoT TTS.
- Local admin HTTP/TLS management, rules, credentials, event log, update staging, signature verification, slot cleanup and reboot controls.
- Doorbell priority checks and answer preemption.

### Supervisor (current Go source: runtime/device-supervisor)

Files copied into the supervisor command: `main.go`, `main_test.go`, `admin_rules_test.go`, `update_slot.go`, `update_slot_test.go`, `resident_recovery_test.go`.

Observed responsibilities:
- Singleton lock using nonblocking `flock`; validates the bearer token and script path.
- Requires `frida-inject --version` to equal exactly `16.6.6`.
- Finds exactly one zygote-owned `com.xiaomi.micolauncher` process from `/system/bin/ps -A`.
- Launches `frida-inject -p PID -s SCRIPT -i`; consumes stdout as Frida events and writes commands to stdin.
- Launches `logcat -v raw -T 1 MICO.cap:I *:S`; parses OEM ASR/knowledge events.
- Maintains router/dialog association, readiness and fail-open states; controls BLOCK/UNBLOCK/WAITBEGIN/WAITEND/DIRECT/UPDATE_OFFER and ARM-family commands.
- Calls Agent loopback endpoints, tracks answer receiver health, and validates update trial slots before committing.
- On stop, PID change, stream failure or JS exception, it exits fail-open; caller owns process restart policy.

## Legacy module dependency facts

Pinned module is `xiaobot`, Go 1.24.0. Its go.mod declares broad dependencies including Goja/Goja NodeJS, req/v3, zap, websocket, MP4/audio codecs, QUIC, uTLS and crypto/network packages. This is the full legacy module dependency set, not proof that every dependency is required by the XiaoNexus agent. Port only the transitive behavior actually used by the overlaid agent/supervisor.

The overlaid agent imports:
- `xiaobot`
- `xiaobot/deepseekweb`
- `xiaobot/jarvis/openai`
- `xiaobot/runtimeenv`
- `xiaobot/voiceanswer`

The Xiaomi setup overlay additionally imports `xiaobot/miservice`. Root `xiaobot` symbols used by the overlay include configuration loading, timezone setup, hardware command dictionary parsing, Xiaomi client creation, speaker binding and cached SID refresh. These must be mapped to actual source-level call graphs before deciding what to port; do not port unrelated legacy web UI, music, scheduler or JS-engine features merely because they live in the same Go module.

## Frida-RS reuse assessment

Frida-RS is a KernelSU module/supervisor for managing `frida-server`. XiaoNexus uses interactive `frida-inject` with stdin/stdout, plus concurrent logcat routing and a dialog state machine. Therefore Frida-RS is an architectural reference only; it is not a drop-in replacement and its server lifecycle loop cannot replace the XiaoNexus supervisor. Do not copy its source; its repository does not declare a standalone project license.

## Migration design

- Rust workspace will separate shared wire protocol, Agent, and Supervisor.
- Keep Frida executable and JavaScript outside Rust crates as pinned runtime assets.
- Preserve all externally observable paths, JSON fields, HTTP status codes, authentication, limits, and command strings.
- Use small, explicit modules; avoid adding async runtimes or UI frameworks unless required by measured feature needs.
- Keep legacy Go sources and their build path available for baseline comparison.
- The new build must produce ARMv7 Android/Linux binaries and must never trigger device deployment automatically.

## Validation gates

1. Protocol parity: request validation, health JSON, auth, duplicate handling and HTTP status behavior.
2. Agent parity: DeepSeek request/search limits, Xiaomi binding, TTS, admin authentication/rules, update signatures and rollback.
3. Supervisor parity: process selection, exact Frida version, pipes, logcat parsing, routing state machine, fail-open and slot trial.
4. Build parity: reproducible ARMv7 outputs; Frida and Hook SHA-256 unchanged.
5. Device A/B: test both boxes, then swap Go/Rust builds between devices to separate device variance from implementation variance. Compare task success, end-to-end latency, CPU, RSS/PSS, uptime, restart recovery, and native Xiaomi functions.

## Current status

- [x] Confirmed branch and pinned legacy submodule commit.
- [x] Confirmed Go build overlay and actual source copy paths.
- [x] Confirmed current Agent HTTP request and health contract from source.
- [x] Confirmed Frida injection and logcat process model.
- [ ] Complete full Go call-graph/dependency map and license inventory.
- [x] Implement shared query protocol validation, Agent rule validation, Supervisor OEM/Frida parsing, dialog router/expansion logic, and update-slot/audio-state helpers (source ports with unit tests; CI execution pending).
- [ ] Port Agent business and admin features.
- [ ] Port Supervisor state machine, including router/dialog state, concurrent Frida/logcat lifecycle and fail-open controls.
- [ ] Add isolated Rust ARMv7 build workflow.
- [ ] Run all automated parity tests and two-device A/B.

## First Rust implementation slice

Added `rust/crates/xiaonexus-protocol`:
- Rust request types match the Go `/v1/query` JSON fields and lowercase kinds.
- Validation mirrors the Go dialog ID (31–32 hex chars), query (1–600 Unicode scalar values), and previous-answer (maximum 1,600) constraints.
- Expansion prompt retains the original query and previous OEM answer.
- Unit tests cover refusal/direct acceptance, missing expansion context, invalid IDs, length limits and prompt construction.

Added initial `rust/crates/xiaonexus-supervisor` parser module:
- Parses final `SpeechRecognizer.RecognizeResult` and only the OEM `Template.General` card whose skill icon is `智能问答`.
- Parses Frida `gate_accepted`, ARM acknowledgements and ARM reason messages.
- Reproduces zygote-owned OEM PID selection and the exact `frida-inject -p PID -s SCRIPT -i` argument vector.
- Unit tests cover these protocol boundaries.

The Agent and Supervisor executable entrypoints intentionally exit with code 78 and print that they are not deployable. This prevents an incomplete Rust scaffold from being mistaken for a working replacement. The new workflow is isolated from the existing Go release workflow and is intended to run workspace tests plus Android API 27 ARMv7 smoke builds. No workflow result has yet been verified; source additions are not treated as passing tests.

## Open-source reuse check (GitHub)

- `johnlepikhin/miio-proto` is a Rust MIIO **LAN UDP device protocol** crate (MIT/Apache-2.0). Its README and source show UDP handshake plus AES-CBC packet transport; it does not implement Xiaomi cloud account login, cached SID/passToken renewal, MiCloud device discovery, MIoT cloud commands or the LX04 native TTS path. It is therefore not a substitute for XiaoNexus's `miservice` / Xiaomi cloud behavior. Its implementation also depends on Tokio full, so importing it would add an unnecessary runtime for the current cloud API scope.
- No complete Rust implementation was found in the GitHub code search that covers the specific Xiaomi account + MiCloud + MIoT TTS features used by this LX04 Agent. These interfaces will need a behavior-preserving Rust port with captured fixtures; no new unsupported protocol assumptions should be introduced.
- The DeepSeek/OpenAI-compatible portion is ordinary HTTPS JSON/SSE and can be implemented directly with a small Rust HTTP client and serde rather than importing a broad chatbot framework.
- The Frida-RS project remains a reference only: its `frida-server` service model is incompatible with XiaoNexus's interactive `frida-inject` pipe protocol.

## Current implementation boundary

The Rust workspace currently contains real, limited source ports for the shared query contract, admin rule validation, OEM/Frida message parsing, OEM PID selection, Frida argument construction, audio-state inspection, dialog correlation/expansion state machine, and update-slot trial commit. The two binary entrypoints remain deliberate non-deployable stubs (exit 78). The original Go programs are untouched and still define the production behavior.

GitHub commit/check inspection currently returns zero check runs for the latest branch commits. The local execution environment also has no `rustc` or `cargo`, so no successful Rust compilation or test run is claimed. The workflow file exists, but its successful execution must be observed before treating these ports as validated.

The latest source slice adds a Rust router port for the existing five-minute dialog retention, 12-second gate deadline, 60-second short-expansion context, five-minute explicit expansion context, 64-dialog cap, duplicate gating, and OEM knowledge-card correlation. This is still a source-level port only; the state machine has not yet been wired into the live process supervisor or run against the Go test corpus.


## 2026-11-27 validation follow-up

- A source-level review found a malformed literal `\n` sequence in the Rust update-slot unit test; this would have prevented Rust parsing. Fixed in commit `de6611c7acefa1535d93fe9b70809dd48c0fd19d`.
- The fix triggered GitHub Actions run [#17](https://github.com/jarod520/XiaoNexus/actions/runs/46053318995). At the time of this update, checkout succeeded and the stable Rust toolchain setup was still in progress; workspace tests and Android ARMv7 build had not yet started. No passing result is claimed.
- The current Rust binaries remain deliberate exit-78 placeholders. The next migration work must port the actual Agent service, Xiaomi account/session + MIoT speaker binding/TTS, DeepSeek/OpenAI-compatible request path, admin/config/update verification, and then connect the Supervisor's Frida injector and logcat event loop. The Frida 16.6.6 runtime and Hook JS remain excluded from migration.
- The legacy XiaoSeek submodule is pinned to `5c05b9ad090f21265a440160345ed54d95e24783`; the XiaoNexus Go runtime imports its `client/miservice`, `client/voiceanswer`, `client/deepseekweb`, `client/jarvis/openai`, and `client/runtimeenv` packages. These package call paths—not the whole unrelated upstream client—define the migration surface.
