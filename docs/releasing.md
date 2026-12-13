# Creating Orbis releases

The `Release` GitHub Actions workflow builds the `orbis` application in release
mode for Linux x86_64, Windows x86_64, and macOS (the architecture provided by
the `macos-latest` runner).

Each package contains the application executable, the engine assets directory,
the README, and the MIT license. The release workflow also generates a
`SHA256SUMS` file and creates a **draft** GitHub Release so the packages can
be checked before publication.

## Create a release from a new tag

Push a tag whose name starts with `Rev`:

```powershell
git tag Rev04
git push origin Rev04
```

Pushing the tag starts the release workflow. Once all platform builds succeed,
GitHub creates a draft Release associated with that exact tag.

## Create a release from an existing tag

Existing tags do not trigger a `push` event retroactively. To build one of
them, open **Actions → Release → Run workflow**, select the repository's default branch (`master`), and
enter the existing tag name (for example `Rev03`) in the `tag` field.

The workflow checks out the selected tag, not the current `dev` branch, so
the binaries correspond to the tagged commit.

## Publish

Review the generated archives and checksums in **Releases**. Publish the draft
manually when the packages are ready.

The Linux executable requires a Vulkan-capable system with the Vulkan loader
and a compatible graphics driver installed.
