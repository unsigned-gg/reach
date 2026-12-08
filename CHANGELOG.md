# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0](https://github.com/unsigned-gg/reach/compare/v0.0.1...v0.1.0) (2026-12-08)


### Features

* apply terrarium federation standards ([d1ad313](https://github.com/unsigned-gg/reach/commit/d1ad313b9ca2a71c7af3b3c5080959f40fd96725))
* CI/CD overhaul + process restart loop + zero clippy warnings ([ea74fa4](https://github.com/unsigned-gg/reach/commit/ea74fa43f166f0367fc8fcfcecdfba1303acffa3))
* colored CLI output + docs refresh ([da5c4b4](https://github.com/unsigned-gg/reach/commit/da5c4b47d5871d4d039484476f4827d30dec8601))
* design complete type system across all layers ([c0da9e6](https://github.com/unsigned-gg/reach/commit/c0da9e642b598e0e0c53c96a000c4096422ac9f8))
* implement all CLI commands and Docker client ([1af0136](https://github.com/unsigned-gg/reach/commit/1af0136458f340efd1ebddd6c7e5fbfbd4828c15))
* initial project scaffold ([733edfe](https://github.com/unsigned-gg/reach/commit/733edfe88a706914cd3988dd25a934e9e9b7406f))
* **reach:** add --extra-port for ad-hoc port publishing on create ([073aad1](https://github.com/unsigned-gg/reach/commit/073aad16cce239df129571bbdb88bf24ddf89ff4))
* **reach:** add page_text, auth_handoff tools and Chrome profile persistence ([1874977](https://github.com/unsigned-gg/reach/commit/1874977889b96d1e01f80a09bc849c0b0e2830db))
* scraper MCP tools, self-healing agent loop, CDP proxy contexts ([#12](https://github.com/unsigned-gg/reach/issues/12)) ([0f883f7](https://github.com/unsigned-gg/reach/commit/0f883f72bc034b5f21a0b7dd9fab813e1a5ee850))


### Bug Fixes

* **ci:** drive release-please from the workspace version ([#16](https://github.com/unsigned-gg/reach/issues/16)) ([49c6b2f](https://github.com/unsigned-gg/reach/commit/49c6b2f9e4f6151ca5e650ca729ec0ea473dde8d))
* **cli:** bind published sandbox ports to 127.0.0.1 ([1fa3e18](https://github.com/unsigned-gg/reach/commit/1fa3e1855a75973e8a3d9d1fd01f24d4e314c25d))
* **cli:** log to stderr; correct claude mcp add hint ([cadeb80](https://github.com/unsigned-gg/reach/commit/cadeb80b560cae4f92d303b948024c87033f4891))
* **container:** remove build-only npm from the runtime image ([452af00](https://github.com/unsigned-gg/reach/commit/452af00837219308522d888af22260f41a18d19d))
* **deps:** bump rusqlite to 0.41 for RUSTSEC-2026-0459 ([750cdf3](https://github.com/unsigned-gg/reach/commit/750cdf36d0445067a3980803b042f1015d3d0975))
* **docker:** locate Playwright chrome-linux64 and fail build if missing ([fec97c2](https://github.com/unsigned-gg/reach/commit/fec97c2fc926f327c6a285bd5d9ac5e028bdb2bb))
* **docker:** use mirrors.edge.kernel.org for apt ([a1d1d24](https://github.com/unsigned-gg/reach/commit/a1d1d2405d5ffeca9a631163f12742cb70785ab7))
* **reach-cli:** resolve the active Docker CLI context when DOCKER_HOST is unset (CER-3687) ([1ec0cb3](https://github.com/unsigned-gg/reach/commit/1ec0cb303364919c90c2e7f8eb62d4103c084903))
* **reach-cli:** resolve the active Docker CLI context when DOCKER_HOST is unset (CER-3687) ([d662809](https://github.com/unsigned-gg/reach/commit/d66280979a075ecbca65f497d3d70ff85c2838fb))
* scrapling 0.4.3 API + websockify pip install + X11 socket dir ([fe5175b](https://github.com/unsigned-gg/reach/commit/fe5175bcb9e9a265244e5afc06feb76b4768de37))
* **screenshot:** disable base64 line wrap to avoid STANDARD decoder reject ([92ea402](https://github.com/unsigned-gg/reach/commit/92ea4025357e0cdf002ae37b33db1cfde315b52f))
* **security:** clear Trivy HIGH findings and cargo-audit protobuf advisory ([#15](https://github.com/unsigned-gg/reach/issues/15)) ([a3a1acb](https://github.com/unsigned-gg/reach/commit/a3a1acbe92eab843d22da05cac8a03f7aa7e8016))

## [Unreleased]

### Added

- Complete type system: 5 layers, 1197 lines covering sandbox, container, MCP, and CLI types.
- All 8 CLI commands fully implemented: create, destroy, list, connect, exec, serve, vnc, screenshot.
- Docker client integration via bollard for container lifecycle management.
- All 8 MCP tools implemented: screenshot, click, type, key, browse, scrape, playwright_eval, exec.
- 88 tests passing (52 unit + 36 e2e) covering CLI commands, Docker operations, and MCP tools.

### Fixed

- Scrapling 0.4.3 API compatibility: use Fetcher/StealthyFetcher with `.get()` instead of `.fetch()`.
- websockify pip install and X11 socket directory creation in Docker image.

## [0.0.1] - 2026-04-02

### Added

- Cargo workspace with two crates: reach-cli and reach-supervisor.
- reach-cli with command scaffolds: create, destroy, list, connect, exec, serve, vnc, screenshot.
- reach-supervisor with PID 1 process supervision, health API, and Prometheus metrics endpoint.
- Multi-stage Dockerfile: Rust builder + Ubuntu 24.04 runtime with Xvfb, openbox, x11vnc, noVNC, Chrome, Playwright, Scrapling.
- Docker Compose with observability profile (Prometheus, Grafana).
- GitHub Actions CI: format, clippy, deny, test, Docker build + smoke test.
- GitHub Actions release workflow: cross-compiled binaries (linux x86_64/aarch64, macOS x86_64/aarch64), Docker image push to ghcr.io, GitHub release.
- Security scanning workflow.
- Makefile with build, dev, lint, test, and container targets.
- Pre-commit hook configuration.
- cargo-deny configuration for license and advisory checks.
- Chrome managed policies (disable updates and first-run).
- Openbox window manager configuration.

[Unreleased]: https://github.com/todie/reach/compare/v0.0.1...HEAD
[0.0.1]: https://github.com/todie/reach/releases/tag/v0.0.1
