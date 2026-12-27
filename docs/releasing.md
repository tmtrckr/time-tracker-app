# Releasing

Pushing to `main` only verifies (type check, tests, builds). A release starts from a tag, and `scripts/release.mjs` is the one way to change a version and create that tag. Do not edit version numbers by hand.

Run it on `main`:

```bash
npm run release -- app 0.6.0        # or patch | minor | major
npm run release -- sdk patch        # plugin SDK, versioned on its own
```

Add `--dry-run` to see what would happen without changing anything, or `--no-push` to create the commit and tag locally and push later, e.g. `npm run release -- app patch --dry-run`. The `--` is required: without it npm keeps the options for itself, and the script refuses to release.

| | App | Plugin SDK |
| --- | --- | --- |
| Tag | `vX.Y.Z` | `plugin-sdk-vX.Y.Z` |
| Writes | `package.json`, `package-lock.json`, `Cargo.toml`, `Cargo.lock`, `backend/tauri.conf.json`, `CHANGELOG.md` | `plugin-sdk/Cargo.toml`, `Cargo.lock` |
| Workflow | `release.yml`: verify, build installers, create the GitHub release, generate package manifests and open the WinGet PR | `release-sdk.yml`: test, publish to crates.io (needs `CARGO_REGISTRY_TOKEN`) |

The script commits `Release <tag>` (no commit if no file changed), tags it and pushes `main` and the tag together.

Release notes are the `CHANGELOG.md` sections since the previous app release. Write entries under `[Unreleased]`; the app release moves them into the version's section.

## Release the SDK first

The app is built against `plugin-sdk/`, so an app release is refused while that directory differs from the tag of its current SDK version. Release the SDK, then the app. The app release does not wait for the SDK to reach crates.io, so check the `Release SDK` run.

The script also refuses when you are not on `main`, `main` is behind `origin`, the tag exists, the version is lower than the current one, the index has staged changes, or a file it writes has uncommitted changes. Other uncommitted files do not matter. It asks `origin` in every mode, `--dry-run` and `--no-push` included.

A release counts once its tag is on `origin`. While the current app or SDK version was committed or tagged but not pushed, further releases are refused and the script prints how to retry or undo it. So with `--no-push`, push the SDK release before releasing the app. If a commit, tag or push fails, follow the printed commands.

## Package manifests

After the installers are built, `release.yml` runs `generate-package-manifests.yml`, which uploads the WinGet, Homebrew Cask and APT files as artifacts and opens a PR to `microsoft/winget-pkgs` (the Homebrew PR is disabled until the DMG is signed). The PR needs the `PACKAGE_MANAGER_PAT` secret and a fork of the target repository. You can also run `Generate Package Manager Manifests` manually for any released version.

## If a workflow fails

Re-run the failed jobs in GitHub Actions. To release an existing app tag again, run the `Release` workflow manually and give it the tag.

`node scripts/release.mjs check <tag>` checks that a tag matches the version files; `notes <version>` prints the release notes.
