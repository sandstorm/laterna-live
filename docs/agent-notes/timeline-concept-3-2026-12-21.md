# Timeline: Mischebenen, KEY, Verlassen (2026-12-21)

Ergänzt `timeline-concept-2026-12-21.md` und `timeline-concept-2-2026-12-21.md`, nach Rückmeldung von Sebastian.

- **Eine oder mehrere Mischebenen, je nach Spuren.** Eine Timeline mit Spuren für eine Mischebene ist eine normale Source.
  Hat sie Spuren für mehrere, schalten diese gemeinsam: Cue und PGM legen sie auf alle, CUT und AUTO auf einer schalten
  alle, hinein und heraus, AUTO mit der Dauer der bedienten. Mischebenen ohne Spur bleiben frei. Ein eigener Modus neben
  Hand ist damit nicht nötig. (`switcher/linked.rs`)
- **Nur eine herausnehmen:** auf ihr eine Szene direkt auf PGM legen. Das koppelt nicht.
- **KEY:** Auf PGM gehören der Timeline die DSKs, für die sie eine Spur mit Clips hat. Was von Hand darauf liegt, ist so
  lange ausgeblendet und danach wieder da. Zum Ausprobieren gewählt. (`me/timeline_keys.rs`)
- **Verlassen:** Jede Mischebene geht zu dem, was auf ihrer PVW liegt.
- **Automix** wartet, solange eine Timeline auf PGM oder PVW liegt.
- **Gesperrt** auf PGM, entsperren durch Halten.
- **Vorschau beim Bauen:** normalerweise PVW, umschaltbar auf die Ausgänge. Noch nicht gebaut.

Offen: ob die Musik beim Verlassen ausblendet oder weiterläuft (entschieden war: ein Schnitt stoppt sie nie; Ausklang ist
ein eigener Knopf), und ob zwei Timelines gleichzeitig zu hören sein dürfen.
