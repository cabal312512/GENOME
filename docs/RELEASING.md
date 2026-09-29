# Release maintenance

1. Update workspace version, Windows resource version, CLI/About labels,
   `CHANGELOG.md`, and `docs/releases/<version>.md` together.
2. Run `scripts/build.ps1 -Test`; inspect the native UI and actual exports.
3. Set `.github/release.json` to the approved version and release-notes path.
4. Push the reviewed main branch. The Windows workflow checks/tests/builds both
   normal and compact MSVC profiles, verifies their decoded outputs agree,
   packages the eight source-free examples and creates SHA256SUMS.txt.
5. A separate publishing job downloads only that run's artifacts. It creates a
   draft release at the tested commit, uploads assets, verifies their sizes and
   hashes from GitHub, then publishes. An existing published tag is never replaced.

PR workflows have read-only repository permission and cannot publish. Release
publication is limited to successful main-branch push/workflow-dispatch builds
and the explicit version in the manifest. The workflow's short-lived token is
used only within GitHub Actions; no credential is stored in source or artifacts.

Re-running a draft release is safe when its tag targets the same commit. Asset
name collisions are accepted only if size/digest agree; no release is overwritten.
Local verification and CI builds do not replace clean-machine GUI testing.

The portable packages include licenses and usage instructions. The single EXE
also embeds third-party notices (`--licenses`). Do not distribute the development
toolchain, personal settings, test logs, private images or research intermediates.
