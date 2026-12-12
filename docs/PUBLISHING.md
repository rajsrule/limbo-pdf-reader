# Publishing a Windows release

1. Choose a new version and update `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, and `src-tauri/tauri.conf.json`. Run `npm install --package-lock-only` and a Cargo build after changing the manifests to refresh the lockfiles.
2. Update `docs/RELEASE_NOTES.md`. Run the checks, commit, and push the commit to `main`.
3. Tag that commit. For example, run `git tag v0.2.1` and then `git push origin v0.2.1`.
4. Open the [Windows release workflow](https://github.com/rajsrule/limbo-pdf-reader/actions/workflows/release.yml) and verify that it passed. It publishes a draft once the setup executable, checksum, signature, and `latest.json` are attached. These files should all belong to the same build. The app reads the manifest from the latest stable release.

The workflow needs the existing `TAURI_SIGNING_PRIVATE_KEY` Actions secret. If the key is encrypted, set `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` as well. Keep an offline backup of the same key. A release signed with a replacement key cannot be installed by existing copies that trust the original public key.

For notes-only changes, open the release in GitHub, click **Edit**, update the notes, and click **Update release**. Use a new version and tag for a replacement installer. [GitHub release documentation](https://docs.github.com/en/repositories/releasing-projects-on-github/managing-releases-in-a-repository)
