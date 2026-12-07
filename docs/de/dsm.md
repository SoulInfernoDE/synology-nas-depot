# Auf einer Synology-NAS

[English](../en/dsm.md)

Smart NAS Depot gibt es als Paket für DSM 7, mit einer eigenen App. Nichts muss getippt
werden: Pakete, Teilen und wer sie beziehen darf, wird alles in der App gewählt.

## Installieren

1. `nasdepot_<version>_dsm7_x86_64.spk` für Modelle mit Intel und AMD oder
   `nasdepot_<version>_dsm7_aarch64.spk` für ARM-Modelle mit 64 Bit von den
   [Releases](https://github.com/SoulInfernoDE/synology-nas-depot/releases) laden.
2. Im Paket-Zentrum **Manuelle Installation** und die Datei wählen. DSM warnt, dass das
   Paket nicht von Synology ist; es ist nicht von Synology signiert, wie kein Paket
   anderer Herausgeber.
3. **Smart NAS Depot** im Hauptmenü öffnen.

DSM legt einen freigegebenen Ordner **SPK** an. Was dort mit File Station hineingelegt
wird, wird ebenfalls angeboten. Einstellungen und Datenordner liegen im eigenen Ordner des
Pakets, den DSM bei Updates und neuen Installationen behält.

## Die App

- **Start** sagt in einem Satz, ob alles läuft, wie viele Pakete angeboten werden und wie
  viele warten, und schlägt die nächsten Schritte vor.
- **Pakete:** `.spk`-Dateien hineinziehen oder auswählen. Jede wird zuerst geprüft; was
  nicht besteht, wird nicht angeboten, und die App sagt, warum. Uploads aus einer CI
  warten hier, bis sie freigegeben oder abgelehnt werden. Jede Version lässt sich in einen
  anderen Kanal verschieben oder zurückziehen.
- **Teilen:** Gruppen bekommen Pakete, die sonst niemand sieht. Jedes Gerät bekommt eine
  eigene Adresse, die einmal angezeigt wird und zurückgenommen werden kann.
- **Wer darf beziehen:** nur diese NAS, das Heimnetz oder das Internet über den Reverse
  Proxy von DSM mit HTTPS. Die App schreibt die Einstellungen, prüft sie vorher, und die
  Paketquelle startet mit ihnen neu.
- **Für Entwickler:** Uploads aus einer CI mit Tokens und das Protokoll.

Die App folgt der Sprache von DSM, Englisch oder Deutsch, und dem hellen oder dunklen
Modus des Systems; beides lässt sich in der App umstellen.

## Paket-Zentrum auf derselben NAS

**Verbinden** auf der Startseite trägt `http://127.0.0.1:8086/` als Paketquelle des
Paket-Zentrums ein. Die Pakete erscheinen unter **Community** und werden wie andere
aktualisiert.

## Wer Pakete beziehen darf

| Auswahl | Lauscht auf | Adresse für andere Geräte |
|---|---|---|
| Nur diese NAS | `127.0.0.1` | keine |
| Heimnetz | allen Adressen, nur private Netze zugelassen | `http://<die NAS>:8086/` |
| Internet | `127.0.0.1`, hinter dem Reverse Proxy von DSM | `https://<dein Name>/` |

Für das Internet muss ein Name auf deinen Anschluss zeigen und Port 443 an die NAS
weitergeleitet sein. Die Regel für den Reverse Proxy kann die App anlegen.

## Schutzschichten auf DSM

DSM 7.2 läuft auf Linux 4.4 oder 5.10. Diese Kernel bieten weder Landlock noch den Filter
für Systemaufrufe (seccomp), die Smart NAS Depot anderswo nutzt. Auf DSM schützt es, dass
jede Rolle ein eigener Prozess ist und als eigener Benutzer ohne Rechte läuft, und dass
nur diese NAS eine Antwort bekommt, bis du etwas anderes wählst. Die App zeigt an, welche
Schutzschichten fehlen.

## Grenzen

- Ausprobiert mit Virtual DSM 7.4.1 (x86_64). Echte Modelle und ARM sind noch nicht
  ausprobiert.
- Nur Administratoren von DSM können die App benutzen.
- Die Einstellungsdatei `nasdepot.toml` schreibt die App; Änderungen von Hand werden beim
  nächsten Speichern in der App ersetzt.
