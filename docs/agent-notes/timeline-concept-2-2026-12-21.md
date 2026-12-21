# Timeline: Nachtrag zum Konzept (2026-12-21)

Ändert `timeline-concept-2026-12-21.md` in vier Punkten, nach Rückmeldung von Sebastian.

## 1. Eigene Presets

Die Presets der Timeline liegen in der Timeline (`timeline.json`), nicht bei der Szene. Wer live ein Preset überspeichert,
ändert damit keine Show. Clips folgen weiter ihrem Preset, jetzt dem der Timeline. Zieht man eine Szene hinein, werden
ihre Presets einmal kopiert, damit man nicht bei null anfängt.

## 2. Mehrere Geräte zugleich

Nicht mehr „ganze Timeline mit Versionsnummer, veraltete wird abgelehnt“, sondern Abgleich: Jedes Gerät schickt nur, was
es geändert hat (`TimelineEdit`: dieser Clip, dieser Song, dieses Preset), der Switcher führt die gültige Fassung und
schickt sie an alle. Ändern zwei Geräte Verschiedenes, bleibt beides; ändern sie dasselbe, zählt das spätere. Was ein
Zug ändert, kommt als eine Liste an. Undo nimmt nur die eigenen Änderungen zurück.

## 3. Bauen und Fahren getrennt

- **Eigener Hauptmenüpunkt „Timelines“** neben Live und Edit: die Liste der Timelines und der Editor (Library oben,
  SEL-Streifen für den Clip, Timeline unten, Vorschau). Damit entfällt der Editor unten im Live-Reiter.
- **Live** zeigt eine Timeline nur an: Name, Songteile, Position, Play, Stop, Ausklang. Clips, Werte und Presets lassen sich
  dort nicht ändern.
- Die Sperre gehört zur Timeline, nicht zur Seite: Der Switcher lehnt Änderungen ab, von jedem Gerät.

## 4. Offen

- Wann eine Timeline gesperrt wird. Vorschlag: von selbst, sobald sie auf PGM geht; entsperren nur bewusst (gedrückt
  halten), dann wirken Änderungen sofort auf Sendung.
- Weiter offen: „wieder runter“ (siehe das erste Dokument).
