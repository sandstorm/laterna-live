# Konzept: Cue-Liste, OSC, Ton-Ausgabe, Timeline (2026-12-21)

Stand: Vorschlag, nichts davon ist gebaut. Offene Entscheidungen stehen am Ende.

## Kurz

- **Cue-Liste zuerst.** Ein GO-Knopf, eine Liste, jeder Cue sagt nur, was sich ändert.
- **Die Timeline ist keine zweite Bedienung neben der Liste, sondern der Inhalt eines Cues.** GO startet „Song 3“, darin
  läuft eine Timeline zur Musik; am Ende geht die Liste weiter. So bleibt es live bei einem Knopf.
- **OSC** wird ein eigener Adapter wie der APC: steuert alles, was die Weboberfläche kann, und meldet den Stand zurück.
- **Ton** läuft über benannte Busse (Saal, Monitor, Stream), die auf Kanäle eines Geräts zeigen.
- Für die Cue-Liste braucht es kein fertiges Widget. Für die Timeline gibt es ein gut passendes: `real-timeline-editor`.

## 1. Cue-Liste

Ein Cue hat Nummer, Name, Notiz, Farbe und Inhalt:

| Teil | Beispiel |
|---|---|
| Je ME: Szene, Preset, Übergang | STAGE: `16v-light-lines`, Preset 3, AUTO 2.0 s; LED: bleibt |
| Je ME: Keys | DSK 1 an: Bauchbinde |
| Ton | `intro.wav` auf Saal starten; laufenden Ton in 3 s ausblenden |
| OSC | `/licht/cue/12/go` an das Lichtpult |
| Weiter | auf GO, nach 10 s, am nächsten Takt, wenn der Ton zu Ende ist |

**Nur Änderungen, wie am Lichtpult (Tracking).** Was ein Cue nicht nennt, bleibt. Springt man zu Cue 12, rechnet
Laterna den Zustand aus 1 bis 12 zusammen, das Bild stimmt also auch nach einem Sprung oder zurück.

**Aufnehmen statt eintippen.** „Cue speichern“ nimmt, was gerade auf Sendung ist, und schreibt den Unterschied zum
vorigen Cue. Danach kann man ihn bearbeiten.

**Bedienung live**

- GO (groß, beim Drücken), Zurück, Stopp. Taste, APC (der freie runde Knopf rechts), OSC.
- Der nächste Cue wird vorgeladen und liegt auf PVW: grün heißt weiter „kommt mit dem nächsten Take“.
- Man darf jederzeit von Hand eingreifen. Die Liste merkt sich nur, wo sie steht; der nächste GO setzt nur, was sein Cue
  nennt.
- Ein eigener Reiter **Live | Cues | Edit** zum Bauen; in Live eine schmale Zeile: jetzt, als Nächstes, GO.

**Was im Kern fehlt** (heute nicht möglich, wird für Cues gebraucht)

- Eine Übergangszeit setzen. Es gibt nur ±0,25 s.
- Mehrere MEs im selben Bild umschalten. Heute gehen die Befehle einzeln an die Threads der MEs.
- Dieselbe Szene mit zwei Presets. Die Werte gehören der Szene; ist sie auf Sendung, springen sie sofort. Lösung: ein Cue
  blendet die Werte über seine Übergangszeit.

Gespeichert wird in einer eigenen Datei `<show>/cues.json`, nicht in `state.json`: gebaut wird selten, der Stand ändert
sich ständig.

## 2. OSC

Neue Crate `laterna-control-osc` (Bibliothek `rosc`), hängt wie die anderen Oberflächen nur an `laterna-core`.

- **Hinein:** `/laterna/go`, `/laterna/cue/12/go`, `/laterna/me/STAGE/cut`, `…/auto`, `…/pvw s led/x`,
  `/laterna/scene/led/x/speed f 0.5`. Dazu die Kurzform `/go` wie bei QLab, damit vorhandene Fernbedienungen gehen.
- **Zurück** an angemeldete Empfänger: laufender und nächster Cue, Szene auf PGM und PVW je ME, Takt, Restzeit, Fehler. Für
  Chataigne, TouchOSC, Companion.
- **Aus einem Cue heraus** an andere Geräte (Licht, Ton). Ziele haben Namen („Lichtpult“ = Adresse und Port).
- **Sicherheit:** OSC kennt keine PIN. Darum aus, bis man es einschaltet, und eine Liste erlaubter Absender.

## 3. Ton-Ausgabe

- Laterna gibt heute keinen Ton aus, hört nur zu (`cpal`). `cpal` kann auch ausgeben.
- **Busse:** Saal, Monitor, Stream. Ein Ton-Cue nennt Busse und Pegel, Setup ordnet jedem Bus Gerät und Kanäle zu.
- **Mehrere Kanäle an einem Interface** ist der gute Weg: alle hängen an derselben Uhr.
- **Mehrere Geräte zugleich** laufen auseinander, weil jedes seine eigene Uhr hat. Auf dem Mac kann ein Hauptgerät
  (Audio-MIDI-Setup) das ausgleichen; für Laterna ist es dann ein Gerät. Selbst nachregeln erst, wenn das nicht reicht.
- **Vorteil für die Bilder:** eigener Ton geht ohne Umweg in Takt- und Pegelerkennung, ohne Mikrofon oder Loopback.
- Je Bus eine Verzögerung in ms, damit Ton und LED-Wand zusammenpassen.
- Ton über SDI/HDMI (DeckLink) ist getrennt davon und kommt später.

## 4. Timeline

Ein Cue vom Typ „Timeline“: eine Tonspur, je ME eine Spur mit Szenen als Clips, Spuren für Keys, Kurven für Werte
(Helligkeit, `speed`), Ereignisse (OSC). Die Uhr ist die Position im Ton, nicht die Wanduhr. Abgespielt wird in Rust, der
Browser bearbeitet nur; Kurven rechnet `laterna-algo-keyframes`, das es schon gibt.

Sinnvoll für Songs, Trailer, Einspieler. Nicht für Reden und Moderation: dort weiß niemand die Zeit vorher.

### Wie werden Timelines im Web gebaut?

Fast immer als eine Zeichenfläche (Canvas, bei sehr vielen Elementen WebGL), nicht als HTML-Elemente. Zeit wird in Pixel umgerechnet, nur
der sichtbare Teil gezeichnet, Treffer und Einrasten rechnet man selbst. Das Zeichnen ist der kleine Teil; Ziehen,
Einrasten, Rückgängig, Kopieren und Kurven sind die eigentliche Arbeit.

| Baustein | Kann | Lizenz | Urteil |
|---|---|---|---|
| **real-timeline-editor** | Clips, Kurven, Ton mit Wellenform, Ereignisse, Taktraster, Verschachtelung, Rückgängig | MIT | **passt am besten**: reines TypeScript, keine Abhängigkeiten, die App behält die Uhr |
| animation-timeline-js | nur Keyframes zeigen und ziehen | MIT | zu wenig, seit 2024 still |
| cables.gl | Keyframes, Kurven, Clips | MIT | hängt am ganzen cables-Editor (dessen GL-Zeichner und Oberfläche); Herauslösen lohnt nicht |
| Theatre.js | Kurven, sehr schön | Kern Apache, Editor AGPL | Editor-Lizenz passt nicht, seit 2024 still |
| wavesurfer.js | Wellenform, Bereiche | BSD | keine Timeline; brauchen wir nicht, wenn das erste passt |
| peaks.js | Wellenform, Punkte | LGPL | ebenso |

**Vorsicht bei `real-timeline-editor`:** Version 0.1, alles vom 2.10.2026, zwei Sterne, ein Autor. Dagegen spricht wenig, wenn
wir es wie eigenen Code behandeln: etwa 6.500 Zeilen mit Tests, als feste Kopie im Repo statt `npm install` von GitHub.
Bedient wird es über Zeiger, Mausrad und Tasten; Gesten für zwei Finger (Zoom) habe ich nicht gefunden, am iPad müssten wir
sie ergänzen. Gelesen, nicht ausprobiert.

## 5. Reihenfolge

1. **Cue-Liste ohne Ton:** Datei, Kern, GO in Web, Taste und APC, Reiter „Cues“. Für sich schon nützlich.
2. **OSC** hinein, zurück und aus Cues.
3. **Ton:** Datei abspielen, Busse, Weiter am Ende des Tons, direkt in die Takterkennung.
4. **Timeline:** erst ein Versuch mit dem Widget an einem echten Song, dann entscheiden.

Jeder Schritt ist einzeln brauchbar; nach jedem kann man aufhören.

## Zu entscheiden

1. Wofür zuerst: Ablauf mit Rednern (dann reicht 1 und 2 lange) oder Shows zu fester Musik (dann Ton und Timeline früher)?
2. Eine Liste für die ganze Show oder je ME eine eigene? Vorschlag: eine.
3. „Mehrere Ton-Ausgänge“: mehrere Kanäle an einem Interface oder mehrere Geräte?
4. Wer führt mit OSC: Laterna gibt den Takt an oder folgt sie dem Licht- oder Tonpult?
