# Changelog

Version = tag (number scheme 0.N.x: appending = x, a break = N). No tag is set by the work branch.

## 0.1.0

### English

- First version: the `tar.gz` installer, removal, the list of installed files and its check, moved from fs-packages behind `OsBackend`.
- Installing takes the verified bytes and their proof; no file is read again after the check.
- Fixed while moving: a size written only in a PAX record no longer slips past the size limit.
- Written with the help of Claude (Anthropic).

### Deutsch

- Erste Fassung: der `tar.gz`-Installer, das Entfernen, die Liste der installierten Dateien und ihre Prüfung, aus fs-packages hinter `OsBackend` verschoben.
- Das Installieren nimmt die geprüften Bytes und ihren Nachweis; nach der Prüfung wird keine Datei erneut gelesen.
- Beim Verschieben behoben: eine Größe, die nur in einem PAX-Eintrag steht, kommt nicht mehr an der Größengrenze vorbei.
