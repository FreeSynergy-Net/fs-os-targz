OBSOLETE: replaced by fs-os-linux. Kept only to copy from, until the tar.gz part lands in fs-os-linux. Never build on it, never fix it.

# fs-os-targz

The OS object of the format `tar.gz`, key `tar-gz`, behind the trait `OsBackend` of `fs-kernel-interfaces`.

Built with `TarGz::new(root, running, stage)`. By command it serves:

- `package.install`, `package.update`: record = package name, arguments `version`, `digest` (SHA-256 of the checked file) and optionally `source`. The bytes and their proof (`Verified`) are taken from the `Stage`, never from the command; they are measured, unpacked into `packages/<name>/<version>/`, listed, and `current/<name>` is switched. Links, special entries, paths that leave the folder and archives over the limits are refused. Withdrawing the staged file cancels and leaves everything as it was.
- `package.restore`: record = name, argument `version` = the version that was active before; without it the version just installed is taken away. A system that already is as asked (that version, or nothing and none asked) stays as it is. Everything else the object decides by its own record (`replaced/<name>`, written when the `current` link is switched): `version` must be what that switch replaced, and without `version` there must have been nothing before; else `not-restored`. Either way the record is used up.
- `package.uninstall`: record = name.
- `package.commit`: record = transaction name. Install and update with the argument `transaction` are only noted; the commit switches them one by one and puts back what it switched when not all arrive. Only for an object built with `collecting(bounds)`, and only over the connection, person and actor of the first note. An archive that cannot be unpacked is found at the commit, not at the note.

What the commands mean (known arguments only, the proof of the bytes, the way back) is `fs-lib-package-command`; here is the format.

The list of installed files: `verify`, `owner`, `ManifestStore`, `record_install`. Permission bits of the archive are not taken: a file is `755` when it can be run, `644` otherwise.

Not here: catalog, signature decision, download, who may send a command, commands on the PATH, menu entries, the package lock, the check whether a program runs (handed in as `RunningCheck`).

Not released and not published.

Moved from `fs-packages`. Pattern: Strategy. Licence: MIT OR Apache-2.0. Claude (Anthropic) helped write this code.
