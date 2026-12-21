# Konzept: Timeline (2026-12-21)

Ersetzt Abschnitt 4 von `cue-list-concept-2026-12-21.md` (dort noch mit `real-timeline-editor`: verworfen, das Paket ist
ein einziger KI-Commit). Die Timeline kommt vor der Cue-Liste. Vorlage für die Bedienung: der vierte Demo-Entwurf (Artifact
„Timeline für Laterna“).

## Entschieden (Sebastian)

- **Die Timeline ist eine Szene**: eine Spalte in einer Bank, mit PVW, PGM, CUT und AUTO wie jede andere.
- **Aufbau in Operate:** oben Raster (zugleich die Library), Mitte der vorhandene SEL-Streifen (zeigt den gewählten Clip),
  unten die Timeline. Sie geht mit SEL auf ihrer Spalte auf. Kein zweiter Inspector.
- **Clip = Szene + Preset.** Er folgt seinem Preset, wenn das neu gespeichert wird. Was Keyframes hat, bleibt im Clip.
- **‹ ◆ ›** an jedem Wert, Raute wie in Resolve; kein Kurveneditor. Übergänge: weich, linear, halten.
- Ziehen aus dem Raster, live wie in Resolve; ein Magnet statt Bar/Beat/Off.
- Mehrere Songs hintereinander, keiner muss bei 0:00 beginnen. Takt wird erkannt und ist von Hand korrigierbar.
- **Endlos:** Die Timeline hat kein Ende und hält nirgends von selbst an.
- **Start nur mit Play**, nicht durch CUT oder AUTO. Musik stoppt nie durch einen Schnitt.
- **KEY-Spur = DSK** des ME, später mehrere.
- Songteile lassen sich sperren, Spuren nicht.

Von mir gewählt, nicht ausdrücklich bestätigt: Werte, die im Clip ohne Keyframe geändert wurden, bleiben auch im Clip
(im Demo mit ↺ zurücksetzbar).

## Was im Konzept fehlte

| Lücke | Lösung |
|---|---|
| Werte gehören heute der Szene und gehen an **alle** laufenden Kopien. Ein Clip würde die Live-Regler derselben Szene verstellen | Jeder Clip läuft in einer eigenen Kopie, die die Live-Werte nicht bekommt |
| Szenen laden im Hintergrund, das dauert | Der nächste Clip jeder Spur wird vorgeladen und wartet an seinem ersten Bild |
| Zwei Clips beim Überblenden, der nächste geladen, dazu PVW: mehr GPU-Last als heute | Höchstens einen Clip voraus laden; Kosten je Clip wie heute messen und anzeigen |
| Die Uhr | Position = Zeit seit Play, gerechnet aus der Show-Uhr. Mit Ton führt das Audiogerät (sonst laufen Bild und Musik auseinander) |
| **Laterna kann keinen Ton ausgeben** | `cpal` für die Ausgabe, Dateien lesen mit einer Crate (Vorschlag `symphonia`), Gerät in Setup, Lautstärke |
| LED-Prozessoren verzögern das Bild | Ein Versatz in ms zwischen Ton und Bild |
| Beat-gesteuerte Werte hören heute auf das Mikrofon | Solange die Timeline läuft, kommen Takt und Pegel aus dem Song |
| Springen: Partikel, Feedback und cables-Patches mit Gedächtnis sehen nach einem Sprung anders aus | Hingenommen; ein Clip beginnt immer bei seiner Zeit 0. Beim Scrubben läuft er von dort, wo er ist |
| Songteile (Intro, Drop) erkennt nichts im Repo, nur Tempo und Takt (`laterna-algo-audio-beat`) | Teile zuerst von Hand setzen |
| Zwei Oberflächen bearbeiten gleichzeitig (iPad und Rechner) | Die Seite schickt die ganze Timeline mit Versionsnummer; eine veraltete wird abgelehnt. Undo lebt in der Seite |
| Wo liegt das? | `<Gruppe>/<Name>/timeline.json`, die Songs daneben. Mehrere Timelines sind möglich |
| Szene gelöscht oder umbenannt, Preset leer | Clip bleibt und zeigt den Fehler, die Spur zeigt an der Stelle nichts; leeres Preset = Standardwerte |
| ME umbenannt | Spuren ziehen mit um, wie Bänke heute |
| Ein ME ohne Spur in der Timeline | zeigt Schwarz |
| Timeline in einer Timeline | nicht erlaubt |
| Automix | nimmt Timelines nie |
| „Keep colours“ | gilt nicht für Clips |
| APC | SEL-Regler gehen auf den gewählten Clip; der freie runde Knopf könnte Play sein |
| Laterna startet mitten in der Show neu | Position wird gespeichert, sie steht dann und wartet auf Play |

## Offen: „wieder runter“

Was passiert, wenn die Show von allen MEs genommen wird. Vorschlag:

1. **Bild weg, Musik läuft:** CUT oder AUTO auf eine andere Szene. Die Zeit läuft weiter, beim Zurückschalten ist die Show
   an der richtigen Stelle. Ihr DSK geht mit ihr.
2. **Ausklang:** ein Knopf neben Play blendet die Musik in einigen Sekunden aus und hält dann an.
3. **Stop:** sofort.
4. Ist die Show nirgends zu sehen und läuft noch, zeigt die Seite das deutlich (Name, Position), mit Stop daneben.

Offen ist auch, was mit einem DSK geschieht, den jemand von Hand geschaltet hat, bevor die Timeline ihn braucht.

## Reihenfolge

1. **Datenmodell** (`laterna_core::show::timeline`): fertig.
2. **Datei und Szene:** `timeline.json` finden, lesen, schreiben; Befehle (bearbeiten, Play, Stop, springen) und Stand.
3. **Bild:** Spur je ME auf PVW und PGM, Vorladen, Überblenden, dann die DSK-Spuren.
4. **Weboberfläche:** Timeline unten in Operate, SEL-Streifen für den Clip, Ziehen aus dem Raster.
5. **Ton:** Ausgabe, Songs, Versatz, Takt aus dem Song.
6. **Takt:** erkennen, von Hand heften.
7. **Mitschreiben** von Reglerbewegungen, APC, Songteile sperren.

Nach 4 lässt sich eine stumme Show bauen und fahren, nach 5 eine mit Musik.
