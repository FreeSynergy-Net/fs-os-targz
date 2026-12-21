# Open work – fs-os-targz

Open items for this repo. Done = tick the line in the same commit that does the work.

- [ ] 21.12. Archive backend repo · repo behind the OS backend contract for tar.gz (work package PK-7)
- [ ] 21.12. Archive transaction: unpack failure found only at commit · a tar.gz that cannot be unpacked is detected at commit (then put back), not at the note; a proposed card adds an early check
- [ ] 21.12. Conformance rule for a removal that does nothing is skipped · the shared rule is skipped for targz; rpm and deb skip the two "keeping fails" rules
- [ ] 21.12. Failed switch does not put back the previous list · a later way back gets a list made afterwards
- [ ] 21.12. Install manifests still one TOML file per package · the manifest store keeps TOML files; import into the database is a later step (storage must be in the database)
- [ ] 21.12. Owner and verify trust name and version read from the list file · own data, not validated
- [ ] 21.12. Restore answers changed: 409 not-restored instead of 403, and restore-none rules · the refusal code changes, a second restore-none now answers ok, and the reviewer must accept the behaviour change (decision needed)
- [ ] 21.12. Restore bound to the replaced fact: second look and reviewer questions · the fact is kept in the replaced folder; reinstalling the active version keeps it as the fact; a second restore-none is refused (decision needed)
- [ ] 21.12. Shared conformance rule for the stage contract missing · the three rules are tested in the object, the rule in the contract crate is missing; stage and module side open
- [ ] 21.12. Tar.gz package has no name check against the record · the archive's name cannot be compared with the record (card T8); the native objects check it only through the system's answer
- [ ] 21.12. Temporary folder name collision in one process · two versions in one process get the same temporary name; safe only under the package lock
- [ ] 21.12. Temporary names and missing flush before the link switch
- [ ] 21.12. Transaction work items 2 to 5 still open · the transaction report lists remaining items outside its round, without describing them
- [ ] 21.12. Update rollback flow and running-check port still in the old installer · the rollback flow moves to the module later; the process check is handed in from outside and needs a home
- [ ] 21.12. Workflow for trait changes lacks an adapter step · the trait-delta workflow has no adapter step; card for workflow maintenance
- [ ] 21.12. Archive read whole before the size limit; long-name and PAX records unbounded · The whole archive was read before any limit was checked (fixed on a stage branch); tar still reads long-name and PAX records into memory without a bound. (started)
- [ ] 21.12. Move to 0.7.0 of the signing and catalog kernels · The same breaking changes as the package command library.
- [ ] 21.12. Verifier hands out no bytes; file read fully into memory · The caller reads a verified file of up to 512 MiB into a buffer and the object measures that buffer.
