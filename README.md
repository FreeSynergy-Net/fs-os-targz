# fs-os-targz

The OS object of the format `tar.gz`, key `tar-gz`, behind the trait `OsBackend` of `fs-interfaces`.

- `TarGz::install`: takes the bytes and the proof (`Verified`) for exactly these bytes, unpacks them into `packages/<name>/<version>/` and switches `current/<name>`. Links, special entries, paths that leave the folder and archives over the limits are refused.
- The list of installed files: `record_install`, `verify`, `owner`, `ManifestStore`.
- By command the object serves only `package.uninstall`. Install and update are not served: a command carries text only.

Not here: catalog, signature decision, download, commands on the PATH, menu entries, the package lock, the check whether a program runs (handed in as `RunningCheck`).

Not released and not published. The contract crates are not on `main` yet: `Cargo.toml` points to a local checkout, so a CI run cannot build this branch.

Moved from `fs-packages`. Pattern: Strategy. Licence: MIT OR Apache-2.0. Claude (Anthropic) helped write this code.
