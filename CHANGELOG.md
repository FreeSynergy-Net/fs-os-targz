# Changelog

Version = tag (number scheme 0.N.x: appending = x, a break = N). No tag is set by the work branch.

## Unreleased

### English

- Changed (breaking, pre-V1 working version, only lightly tested, may change): the declared minimum Rust is 1.95 (`rust-version`), the value the 0.8.6 kernel crates require (it said 1.89 before).
- Changed (breaking, pre-V1 working version, only lightly tested, may change): moved to the 0.8 contract family (fs-kernel-interfaces, fs-kernel-catalogs, fs-kernel-signing 0.8.6, fs-kernel-types 0.2.5; the retired name fs-interfaces is gone, paths are fs_kernel_interfaces); fs-lib-package-command 0.3.0 and fs-lib-system-program 0.1.0 come from the registry instead of git revs.
- Changed (behaviour, pre-V1 working version, only lightly tested, may change): a failed run is told with status 502 (the library's failed) instead of 500; the contract drops the detail of every 500, so the cause of a failed apt/dpkg/unpack run was lost before.
- Several packages in one run (card TX-6): `collecting(bounds)`, argument `transaction`, command `package.commit`; the connection is the one of the sender (`Context::link`). Library 6424330f, contract fs-kernel-interfaces 90f14a5 (v0.5.4).
- Written with the help of Claude (Anthropic).

### Deutsch

- Mehrere Pakete in einem Lauf (Karte TX-6): `collecting(bounds)`, Argument `transaction`, Befehl `package.commit`; die Verbindung ist die des Absenders (`Context::link`). Bibliothek 6424330f, Vertrag fs-kernel-interfaces 90f14a5 (v0.5.4).
- Mit Hilfe von Claude (Anthropic) geschrieben.

## 0.1.0

### English

- First version: the `tar.gz` installer, removal, the list of installed files and its check, moved from fs-packages behind `OsBackend`.
- Install, update, way back (`package.restore`) and uninstall are commands. Install and update take the verified bytes and their proof from the `Stage`; no file is read again after the check; withdrawing the staged file cancels.
- The way back goes only to what the last switch replaced, and only once; the object keeps that fact itself.
- The command rules are the shared library `fs-lib-package-command`. A refused way back is `not-restored` (409); asking for what is already there (also "nothing") answers ok and uses the way back up; unknown arguments are refused on every command.
- Installing writes the list of files itself; the way back brings the earlier list back.
- Permission bits of the archive are not taken over (`755` or `644`); the size and entry limits also hold in the first pass.
- Fixed while moving: a size written only in a PAX record no longer slips past the size limit.
- Written with the help of Claude (Anthropic).

### Deutsch

- Erste Fassung: der `tar.gz`-Installer, das Entfernen, die Liste der installierten Dateien und ihre Prüfung, aus fs-packages hinter `OsBackend` verschoben.
- Installieren, Aktualisieren, Rückweg (`package.restore`) und Entfernen sind Befehle. Installieren und Aktualisieren nehmen die geprüften Bytes und ihren Nachweis aus der `Stage`; nach der Prüfung wird keine Datei erneut gelesen; das Zurückziehen der bereitgestellten Datei bricht ab.
- Der Rückweg führt nur zu dem, was das letzte Umschalten ersetzt hat, und nur einmal; das Objekt merkt sich diese Tatsache selbst.
- Die Regeln der Befehle sind die gemeinsame Bibliothek `fs-lib-package-command`. Ein abgelehnter Rückweg ist `not-restored` (409); die Bitte um das, was schon da ist (auch „nichts“), antwortet ok und verbraucht den Rückweg; unbekannte Argumente werden bei jedem Befehl abgelehnt.
- Das Installieren schreibt die Dateiliste selbst; der Rückweg bringt die frühere Liste zurück.
- Rechte-Bits aus dem Archiv werden nicht übernommen (`755` oder `644`); die Grenzen für Größe und Einträge gelten auch im ersten Durchgang.
- Beim Verschieben behoben: eine Größe, die nur in einem PAX-Eintrag steht, kommt nicht mehr an der Größengrenze vorbei.
