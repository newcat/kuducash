# Making a release

A release is a tag `vX.Y.Z` on `main`. Pushing it starts `.github/workflows/release.yml`,
which builds everything and leaves a **draft** GitHub release. Nothing is public until a
person publishes that draft. A tag `vX.Y.Z-rc.N` (`v0.2.0-rc.1`) makes a pre-release. No
other suffix is allowed: a Windows installer (MSI) version is numeric only, so `build.yml`
gives a release candidate the MSI version `X.Y.Z.N`.

## What the release contains

| File                                                     | Built by                    |
| -------------------------------------------------------- | --------------------------- |
| Windows installers (`.msi`, `-setup.exe`)                | `build.yml`, `windows`      |
| macOS disk image for Apple Silicon (`.dmg`)              | `build.yml`, `macos-arm64`  |
| Linux x86_64 and ARM64 (`.deb`, `.rpm`, `.AppImage`)     | `build.yml`, `linux-*`      |
| `kuducash-server-<version>-linux-<x86_64\|arm64>.tar.gz` | `release.yml`, `server`     |
| `SHA256SUMS`                                             | `release.yml`, `publish`    |
| Image `ghcr.io/newcat/kuducash-server:<version>`         | `docker.yml`, on publishing |

The server package holds the binary, the built UI (`ui/`), `kuducash.example.toml`, the
server README and the license (`just package-server` builds it locally). The image is put
together from these packages, so the image and the package run the same binary. `:latest`
moves only with releases that aren't pre-releases.

The installers aren't signed. In a public repository, each file also gets a GitHub build
attestation (`gh attestation verify <file> --repo newcat/kuducash`).

## Steps

1. **Run the gate that CI doesn't run:** `just perf` on your own machine. Its time budgets
   aren't reliable on shared CI runners. CI runs `just check` and the end-to-end tests
   on the tag itself.
2. **Write the changelog.** Add a section `## X.Y.Z` at the top of `CHANGELOG.md`: what
   changed, for the people who use KuduCash. It becomes the release notes. Commit it on
   `main`.
3. **Tag:** `just release X.Y.Z`. It checks that you're on a clean `main` and that the
   changelog has the section, sets the version in `Cargo.toml` (every crate and app uses
   it), commits that as "Release X.Y.Z", and makes the tag `vX.Y.Z`. It doesn't push.
4. **Push:** `git push origin main vX.Y.Z`. The workflow checks that the tag matches the
   version and is on `main`, runs the CI jobs, builds the installers and the server
   packages, and creates the draft release.
5. **Check the draft** on GitHub: the notes, and every file is there. Install at least the
   desktop app on one system and start the server package or the image.
6. **Publish** the draft. That starts `docker.yml`, which pushes the image.

If a step fails before the draft exists, fix it on `main`, delete the tag
(`git push --delete origin vX.Y.Z` and `git tag -d vX.Y.Z`), and tag again. Once a
release is published, don't move its tag: make a new version instead.

## The book format

The book format is versioned separately from the app (DOM-DATA-MODEL 5). A release that
changes the schema must contain the migration, the new fixture and the increased format
version. Check `git diff v<previous>..main -- crates/kuducash-storage-sqlite/src/sql`
before tagging: any change there needs all three.
