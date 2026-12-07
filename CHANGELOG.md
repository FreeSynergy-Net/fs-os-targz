# Changelog

Version = tag (number scheme 0.N.x: appending = x, a break = N). No tag is set by the work branch.

## 0.1.0

### English

- First version: the `tar.gz` installer, removal, the list of installed files and its check, moved from fs-packages behind `OsBackend`.
- Install, update, way back (`package.restore`) and uninstall are commands. Install and update take the verified bytes and their proof from the `Stage`; no file is read again after the check; withdrawing the staged file cancels.
- The way back goes only to what the last switch replaced, and only once; the object keeps that fact itself.
- Installing writes the list of files itself; the way back brings the earlier list back.
- Permission bits of the archive are not taken over (`755` or `644`); the size and entry limits also hold in the first pass.
- Fixed while moving: a size written only in a PAX record no longer slips past the size limit.
- Written with the help of Claude (Anthropic).

### Deutsch

- Erste Fassung: der `tar.gz`-Installer, das Entfernen, die Liste der installierten Dateien und ihre Prüfung, aus fs-packages hinter `OsBackend` verschoben.
- Installieren, Aktualisieren, Rückweg (`package.restore`) und Entfernen sind Befehle. Installieren und Aktualisieren nehmen die geprüften Bytes und ihren Nachweis aus der `Stage`; nach der Prüfung wird keine Datei erneut gelesen; das Zurückziehen der bereitgestellten Datei bricht ab.
- Der Rückweg führt nur zu dem, was das letzte Umschalten ersetzt hat, und nur einmal; das Objekt merkt sich diese Tatsache selbst.
- Das Installieren schreibt die Dateiliste selbst; der Rückweg bringt die frühere Liste zurück.
- Rechte-Bits aus dem Archiv werden nicht übernommen (`755` oder `644`); die Grenzen für Größe und Einträge gelten auch im ersten Durchgang.
- Beim Verschieben behoben: eine Größe, die nur in einem PAX-Eintrag steht, kommt nicht mehr an der Größengrenze vorbei.
