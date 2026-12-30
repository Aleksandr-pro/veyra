# VEYRA 0.8.9 — stable Android update channel

This release contains the upgraded port cranes and introduces an ordinary,
permanently signed Android application. Preview releases previously used a
different package and generated a fresh development certificate, so they
could not be installed over one another.

## For the player

Install the first stable APK once. It uses package `kz.veyra.drive` and does
not overwrite version-specific preview installations. After this, each
stable update keeps the package, signing certificate and increments Android
versionCode. Android can update the application in place, preserving its
private data (including saved control preferences).

- VEYRA checks for an update silently on opening (no more than every six
  hours after a successful check). The pause menu has an **ОБНОВЛЕНИЯ**
  button for a manual check at any time.
- If a newer version exists, the game shows the current version, available
  version and download size. Download and verification run away from the
  rendering thread, with progress and cancellation.
- Confirm the download, then confirm installation. On first use, Android
  might ask to permit installs from VEYRA. This is Android's system
  setting; the app neither grants it itself nor installs silently.
- Failed, incomplete, mismatched or old packages leave the installed game
  unchanged. There is no need to uninstall the stable version.

## Release mechanism

The stable release always provides three assets: `VEYRA-arm64.apk`,
`VEYRA-update.json`, and `SHA256SUMS`. The in-app updater reads
`https://github.com/Aleksandr-pro/veyra/releases/latest/download/VEYRA-update.json`.
It accepts HTTPS redirects from GitHub release-asset hosts only and validates
the expected versioned URL, package, size, SHA-256 and pinned signing
certificate, and rejects downgrades. Downloaded APKs are private cached
files and only a single read-only URI is temporarily granted to Android's
system package installer.

The signing secret is **VEYRA_SIGNING_BUNDLE**, a private GitHub Actions
repository secret plus private owner backup. It must NEVER be committed,
printed, or sent to anyone else. The stable build requires the permanent
key and fails if the authenticated signer fingerprint changes.
The old test-preview build option retains a disposable debug key, separate
package, and no stable update access.

The release workflow is confined to the branch `release/veyra-updater`.
For future releases, create a tested versioned source commit, then update
`releases/stable-source.json` on that branch to pin the new commit, version
and versionCode. The workflow verifies the exact source, tests, package,
signer and monotonically newer version before publishing a stable release.
No merge into main is required. Prior published versions remain available.

The player need not use GitHub manually once the stable update channel is
configured. A build and public release still need to be produced whenever
the game changes. Physical Android installation must still be checked on
a handset.
