# Argos execution plan

Live status. Update on every meaningful progress.

## Current

- **Active epics:** [m28-ignore-correctness](epics/m28-ignore-correctness/) (`in_progress`, merged in PR #34, awaiting owner-authorized 0.1.12 publish) and [m29-watch-pipeline](epics/m29-watch-pipeline/) (`in_progress`, opened in parallel at the owner's request).
- **Status:** m27 closed; public **0.1.11** published from `b8e608ccba4ea43295848f2d83bfd04f67fdd46c`.
- **Owner approval (2026-09-19):** Policies, monitored mailbox and distribution rights confirmed; completion of public launch authorized after readiness checks passed.
- **Last update:** 2026-11-30 - m28 [PR #34](https://github.com/teamdoticca/argos/pull/34) merged as `a5be853`; 0.1.12 not yet published. m29 watch pipeline rebased onto master on branch `feat/m29-watch-pipeline` (shared watch session, ignore-filtered workspace events, recovery classification, re-arm and root restore); local Windows and Linux gates green; [PR #35](https://github.com/teamdoticca/argos/pull/35) CI green. Owner chose to ship m28 and m29 together as 0.1.12.

## Completed

### m00-foundation (done)

- Local repo, GitHub, English docs, agents/rules/skills

### m01–m06 Workspace Intelligence (done)

- Topology discovery through diagnostics/query APIs

### m07–m12 Change Tracking platform (done)

- Backend abstraction, OS backends, events, recovery

### m13–m14 Packaging & benchmarks (done)

- NuGet C# wrapper; benchmarks + fixtures

### m15-nuget-pack-ci (done)

Path: [docs/done/m15-nuget-pack-ci](done/m15-nuget-pack-ci/)

- Pack/CI for win-x64; native `argos_ffi.dll`; GitHub Packages dogfood

### m16-monorepo-discovery-parity (done)

Path: [docs/done/m16-monorepo-discovery-parity](done/m16-monorepo-discovery-parity/)

- Nested npm + .NET discovery; Mnemon scopes; NuGet `0.1.2`

### m17-typescript-napi (done)

Path: [docs/done/m17-typescript-napi](done/m17-typescript-napi/)

- [x] `argos-napi` + `@teamdoticca/argos`
- [x] win / linux-x64 / darwin-arm64 CI + smoke/watch
- [x] GitHub Packages + **npmjs.org** public `0.1.2`

### m18-document-root-discovery (done)

Path: [docs/done/m18-document-root-discovery](done/m18-document-root-discovery/)

- [x] Scored `document-root` + `guidance-path` discovery
- [x] Shallow docs root preference; release line `0.1.4`

### m19-nuget-org-publish (done)

Path: [docs/done/m19-nuget-org-publish](done/m19-nuget-org-publish/)

- [x] Trusted Publishing OIDC + dual-registry `pack-nuget`
- [x] Gallery metadata + README primary install via nuget.org
- [x] Public **Argos 0.1.4** — <https://www.nuget.org/packages/Argos/0.1.4>

### m20-nuget-multi-rid (done)

Path: [docs/done/m20-nuget-multi-rid](done/m20-nuget-multi-rid/)

- [x] One multi-RID nupkg: win-x64, osx-arm64, osx-x64, linux-x64, linux-arm64 (glibc)
- [x] CI matrix + assemble + smoke (osx-x64 pack-verified)
- [x] Public **Argos 0.1.5** — <https://www.nuget.org/packages/Argos/0.1.5>
- [x] npm line **`@teamdoticca/argos@0.1.5`** on npmjs; GH Packages dogfood `--tag latest`

### m21-planner-root-source-watch (done)

Path: [docs/done/m21-planner-root-source-watch](done/m21-planner-root-source-watch/)

- [x] Flat package roots plan `watch: ["."]` (Tray / Api / Electron-style)
- [x] Planner unit tests
- [x] Public **Argos 0.1.6** — nuget.org + GitHub Packages; npm `0.1.6`

### m22-polyglot-ops-discovery (done)

Path: [docs/done/m22-polyglot-ops-discovery](done/m22-polyglot-ops-discovery/)

- [x] PHP / Python / Go / Android-Gradle / Maven / ops (Dockerfile, Compose, Bicep, azure.yaml)
- [x] Shared skip-dirs + ignore hard-defaults (`vendor`, `.venv`, …)
- [x] Fixture `mixed-polyglot-ops`; `cargo test -p argos-core` green
- [x] Public **Argos 0.1.7** — nuget.org + GitHub Packages; npm `0.1.7`

### m23-public-readiness (done)

Path: [docs/done/m23-public-readiness](done/m23-public-readiness/)

- [x] Licensing, community policies, cross-platform CI, package checks and dependency/history scans.
- [x] [PR #2](https://github.com/teamdoticca/argos/pull/2) merged after verify/npm/NuGet passed on final readiness head b4ed22c.
- [x] Public visibility and anonymous access verified; master/version-tag protections and public security controls enabled.
- [x] Package publication and credential rotation left to a separately authorized release.

### m24-dependency-upgrades (done)

Path: [docs/done/m24-dependency-upgrades](done/m24-dependency-upgrades/)

- [x] TOML 1.1 document parsing, coordinated napi 3/CLI migration and uuid/napi-build patches.
- [x] Clean npm lockfile, expanded Node API smokes and grouped Cargo napi updates.
- [x] Implementation head a2cf551 passed verify 35421342658, npm 35421342774 and NuGet 35421342777; publication skipped.

### m25-package-release (done)

Path: [docs/done/m25-package-release](done/m25-package-release/)

- [x] Aligned versions, protected master-only publication environments and verified registry OIDC trust.
- [x] Green release PR #11, dry runs and public npm/NuGet publication from 96bb168.
- [x] Fresh public consumers, archive contents and registry signatures/provenance verified.
- [x] [v0.1.8 release](https://github.com/teamdoticca/argos/releases/tag/v0.1.8), protected immutable tag and registry artifacts with SHA256 evidence.
- [x] Legacy npm token revoked after OIDC success; unused GitHub secret removed. Intel Mac remains pack-verified only.

### m26-filesystem-library-mode (done)

Path: [docs/done/m26-filesystem-library-mode](done/m26-filesystem-library-mode/)

- [x] Opt-in filesystem-only open mode, filters, coverage, symlink policies, bounded watch/recovery.
- [x] Node/.NET parity; Bookworm packaged-addon validation script; workspace mode preserved.
- [x] [PR #29](https://github.com/teamdoticca/argos/pull/29) merged; public **0.1.10** on npmjs + nuget.org; tag [v0.1.10](https://github.com/teamdoticca/argos/releases/tag/v0.1.10).

### m27-ignore-access-watch-noise (done)

Path: [docs/done/m27-ignore-access-watch-noise](done/m27-ignore-access-watch-noise/)

- [x] Pre-queue drop of non-mutating access; close-after-write preserved; overflow recovery intact.
- [x] Unit + Linux integration + Bookworm Node `followConfined` idle-scan evidence.
- [x] [PR #31](https://github.com/teamdoticca/argos/pull/31) merged; public **0.1.11** on npmjs + nuget.org; tag [v0.1.11](https://github.com/teamdoticca/argos/releases/tag/v0.1.11).

## In progress

### m28-ignore-correctness (in_progress)

Path: [docs/epics/m28-ignore-correctness](epics/m28-ignore-correctness/)

- [x] Root-relative ignore evaluation; outside-root paths use common-ancestor components
- [x] Case-insensitive hard defaults, gitignore and filesystem filters
- [x] Real gitignore semantics via the `ignore` crate; nested files relative to their directory
- [x] Reload ignore rules on rebuild; `find_owner` component boundaries
- [x] Regression tests (11 new, 70 total green on Windows); version 0.1.12 prepared
- [x] Linux gates locally via WSL Docker (71 tests); PR #34 CI green on Windows/Linux/macOS
- [x] PR #34 merged as `a5be853`
- [ ] Owner-authorized publish and tag `v0.1.12`

### m29-watch-pipeline (in_progress)

Path: [docs/epics/m29-watch-pipeline](epics/m29-watch-pipeline/)

- [x] Shared `WatchSession` in `argos-backend`; C ABI and Node binding use it
- [x] Ignore-filtered workspace events; ignored manifests never rebuild; ignore-file edits rebuild once per poll
- [x] Recovery only for overflow / watch-failed / root-unavailable; re-arm on plan change and watch failure
- [x] Root loss degrades once; root return recovers, re-arms and emits `root-restored`
- [x] `eventBufferCapacity` clamp; C ABI panic guard and shared handle borrow
- [x] Regression tests (12 new): 82 green on Windows, 83 green on Linux via WSL Docker
- [x] Owner decision: ships with m28 in 0.1.12
- [ ] Merge [PR #35](https://github.com/teamdoticca/argos/pull/35); owner-authorized publish and tag `v0.1.12`

## Next

1. Bassode pins `@teamdoticca/argos@0.1.11` until 0.1.12 ships.
2. Planned after m29: m30 discovery robustness (unique node IDs, single walk, degraded open on malformed manifests), m31 typed contract and binding parity.
3. Mnemon integration updates and an optional MCP wrapper epic remain separately scoped (not started).
4. Follow the [release checklist](RELEASING.md) for future versions; never republish 0.1.11 or retarget its tag.

## Blockers

None. Intel Mac runtime verification remains a documented platform limitation, not a claim of tested execution.
