# TENTAKEL 1.1

GpuSchlopf r24 · API `tentakel` · Version `1.1.0` · Transport 5 · Prüfkandidat für Windows x64

## Zeitbudget und Temperatur ab r22

Alle Projekte und Karten teilen je Modell ein gleitendes Fenster von 600 Sekunden. Das Grundbudget beträgt 180 Sekunden. Auf einer freien, eindeutig gebundenen Karte kann TENTAKEL bis zu 360 Sekunden insgesamt zusagen. Dafür dürfen weder ein fremder Platz noch eine fremde Buchung oder wartender Bedarf auf der Karte bestehen. Mindestens 256 MiB Speicher müssen frei sein, bei aktiver oder unbekannter Anzeige 1024 MiB. Bereits verbrauchte Zusatzzeit zählt bei Konkurrenz weiter.

Jeder Schritt bleibt auf 180 Sekunden begrenzt. Wer höchstens 20 Sekunden Mindestzeit anfordert, erhält höchstens 20 Sekunden je Schritt. Bei Code 3 steht die Wartezeit für die Mindestdauer in Wort 1 in Millisekunden. Die Bilanz zählt nur den Anteil über dem Grundbudget als Zusatzzeit. Vor der Bestätigung von 23 sichert der Dienst auch das Zeitbuch.

Für 21 und 23 gilt eine Startgrenze von 60 °C. Bei 61 bis 69 °C darf ein laufender Schritt weiterlaufen und mit 24 bestätigt werden. Ab 70 °C, bei fehlender Temperatur oder bei Verlust der eindeutigen Kartenbindung sperrt die nächste Messung ein gewährtes oder laufendes Fenster. Messwerte ab 250 ms Alter sind bei der Entscheidung ungültig. Auch eine reine Statusmessung kann die Sperre auslösen. Abkühlen hebt sie auf dieser Leitung nicht auf. Nach Stillstand nur mit Ausgang 0 und eigener Sitzung abschließen. Der Client überwacht weiterhin selbst und beachtet strengere örtliche Grenzwerte.

Neue Zusatzbuchungen tragen das Präfix `T`. Alte Sternbuchungen werden vollständig angerechnet, auch oberhalb der neuen Grenze. r21 kann T-Einträge nicht lesen. Hinweise zum Wechsel stehen in der [Betriebsanleitung](README.md).

## Prozessende und Leitung ab r24

Aktive TENTAKEL-Aufträge können nicht durch die älteren Aufrufe 10 bis 14 umgangen werden. Beim Trennen prüft der Dienst den Baum unter derselben Sperre erneut. So wird auch eine bereits eingetroffene Endmeldung berücksichtigt. Eine belegte Freigabe beweist keinen erfolgreichen Auftrag. Bei unklarem Ausgang gelten weiterhin die gezielte Statusabfrage und die Abschlussmeldung 26 mit der Ursprungssitzung.

## Fester Schnittstellenstand ab r21

TENTAKEL 1.1.0, Transport 5, unveränderte Grüße, Operationen und JSON-Felder. Keine Anpassung für regelkonforme 1.0- oder 1.1-Clients erforderlich. Die neue Bibliothek prüft auch die Rohantwort auf einen Arbeitsaufruf. Widersprüche bei Auswahl, UUID, Dauer, Status, Rückgabecode oder reservierten Feldern machen die Leitung unbrauchbar. Eine ungültige Antwort bedeutet unklaren Ausgang. Die Arbeit bleibt gesperrt, bis sie gezielt geklärt ist. Auch eine plausible Antwort ersetzt weder die Geräteprüfung vor Ort noch die lokale Überwachung.

Das Format des Auftragsbuchs bleibt erhalten. Der Dienst prüft jeden Satz und verfolgt die zulässige Folge pro Auftragskennung auch über Blockgrenzen. Er versteht einzeln gespeicherte Start- und Endphasen der früheren Stände sowie die kompakte Schrittfolge ab r19. Der Index im Speicher wächst weiter mit der Anzahl unterschiedlicher Aufträge. Keine Löschfrist, keine automatische Kürzung.

Fehlt genau eine der beiden Dateien, bricht der Start ab. Ein vollständiger zusätzlicher Abschnitt wird erst nach Prüfung und Synchronisation bestätigt. Eine beim Schreiben erkannte unerwartete Buchlänge stoppt die Verarbeitung. Keine automatische Reparatur. Im Fehlerfall das ganze Verzeichnis im Stillstand sichern und die Ursache klären. Wenn beide Dateien fehlen, ist dies von einer Ersteinrichtung nicht unterscheidbar. Prüfsummen erkennen versehentliche Beschädigungen, sie garantieren weder Herkunft noch Schutz gegen absichtliche Änderungen oder das Zurückspielen eines alten, konsistenten Bestands.

## Umstieg für Maus

Transport 5 bleibt bei 64 Byte. Der Dienst akzeptiert seit r20 gleichzeitig 1.0.0 und 1.1.0. Der neue Rust-Adapter und die CLI verlangen 1.1.0. Zuerst den Dienst wechseln. Ein alter Dienst weist den neuen Gruß ab. Kein automatischer Rückfall. Die Felder der 13 JSON-Beispiele bleiben bis auf die Version identisch.

| Leitung | Gruß | Antwort mit Generation G und Sitzung S jeweils positiv |
|---|---|---|
| 1.0.0 Bestand | [0,5,1,0,0,0,0,0] | [0,5,G,S,1,0,0,0] |
| 1.1.0 Arbeit | [0,5,1,1,0,0,0,0] | [0,5,G,S,1,1,0,0] |
| 1.1.0 Status | [0,5,1,1,0,1,0,0] | [0,5,G,S,1,1,0,1] |

Nur die aufgeführten Kombinationen akzeptieren. Auf der Statusleitung ist nur 20 zulässig. Der Dienst verweigert 21 bis 27 vor der Verarbeitung mit Code 1. Die Statussitzung ersetzt nie die Ursprungssitzung. Eine freie Arbeitsleitung kann weiterhin 20 ausführen. Für parallele Anzeige eine getrennte Statusleitung verwenden. Keine zusätzliche periodische Abfrage.

Rust-Beispiel unter examples/statusleitung.rs. Im Windows-Paket liest `Windows\statusleitung.exe 7 allgemein 1006` zwei Antworten über dieselbe Leitung, je eine JSON-Zeile. Im Adapter `Statusleitung::verbinden(&home()?)?` einmal bei Bedarf verwenden, danach `status_v1(7, None)` oder `status_v1(7, Some(1006))`. Eine Antwort je Anlass an alle Anzeigen verteilen. Pro Austausch gelten drei Sekunden, der Aufbau hat eine eigene Frist. Bei Timeout, Format- oder Leitungsfehler die Leitung verwerfen. Erst bei neuem Bedarf frisch verbinden. Bei geänderter Generation Altanzeigen verwerfen und offene Kennungen einzeln klären. Der Status berechtigt nie zum Start.

Grau bleibt lokal deaktiviert, Grün bedeutet bereit, Blau erfordert den bestätigten eigenen Lauf. Gelb gilt bei vorübergehender Einschränkung oder kontrolliertem Abschluss. Bei ungeklärtem Auftrag oder Ausfall hat Rot Vorrang vor Blau. Ein unbekannter Ausgang sperrt den Ersatzstart.

## Einstieg

Der Dienst verwaltet GPU-Ressourcen. Das aufrufende Programm startet und überwacht seinen Modellprozess, führt die Berechnung aus und verwahrt das Ergebnis. Der Dienst verarbeitet nur technische Kennungen, Zeit, Speicher, Belegung und die Bestätigung des Clients über die Ergebnisverfügbarkeit. Der Dienst kann die fachliche Qualität oder die tatsächliche Weiterverwendung eines Ergebnisses nicht prüfen.

Ein Windows-Build des Dienstes erfordert Blood nach [blood/README.md](blood/README.md). Die Beispiele und Tests brauchen Rust Stable MSVC und beim ersten Bau Zugriff auf die in Cargo.lock fixierten Crates. Das private Paket enthält zusätzlich fertig übersetzte x64-Programme für den direkten Test. Für den Gerätebetrieb wird der vorhandene NVIDIA-Treiber mit NVML benötigt. Kein zweiter Dienst neben einer laufenden Instanz. Vor einem Wechsel sämtliche Modellprozesse kontrolliert beenden und offene Aufträge klären. Der alte Papierlauf ist kein TENTAKEL-Test.

- `gpuschlopf.exe --dienst` startet den gemeinsamen Dienst im Vordergrund.
- `gpuschlopf.exe --status-v1 7` liest den allgemeinen Status.
- `gpuschlopf.exe --status-v1 7 1006` liest den Status genau einer Kennung. Beispielkennungen dienen der Demonstration. Unbekannte Kennungen liefern einen Fehlerzustand.
- `cargo run --locked --example tentakel` erzeugt 13 feste Testantworten ohne Dienst. Mit angehängtem `-- 7 1006` liest es den laufenden Dienst.
- `cargo test --locked --test tentakel` prüft nach dem Bau des Prüfprogramms den Dienst und `cargo test --locked --lib` die Schnittstelle mit simulierten Geräten.

## Gerätebindung und Temperatur ab Dienst r18

Die Geräteprüfung wurde mit 1.0.0 eingeführt und gilt weiter. Für die beiden P9-Korrekturen ist mindestens Dienst r18 nötig. Die Prüfläufe betreffen TENTAKEL. Altprotokolle 3 und 4 bilden keine Ausweichroute.

Bei Status, Platzvergabe, Prozessanmeldung, Zeitfenster und Startbestätigung (20 bis 24) fordert der Dienst eine Messung an. Gleichzeitige Anfragen können sich eine Messung teilen. Der bisherige 250-ms-Cache gilt hier nicht. NVML liefert bei jeder Dienstmessung PCI-Adresse und vollständige UUID. Eine Platzvergabe bindet die aktive Sitzung an genau dieses Paar. Nach Neustart ist eine Fortsetzung auf Grundlage einer alten Reservierung ausgeschlossen.

Fehlende Temperatur, unbrauchbare Speicherdaten, fehlende oder mehrdeutige Identität schließen die jeweilige Karte von der Auswahl aus. Für neue Plätze gilt die Startgrenze von 60 °C. Eine andere geeignete Karte darf einen neuen Auftrag übernehmen. Eine aktive Zuordnung wird niemals stillschweigend umgelegt.

Ist keine Karte mit den nötigen Messwerten verfügbar oder ist die gebundene Karte für einen aktiven Auftrag nicht mehr sicher nutzbar, meldet 20 den Zustand fehler und den bestehenden Grund keine_karte. Das bedeutet hier „keine für diesen Abruf verwendbare Karte“. Ein allgemeiner Status kann bei einer anderen gesunden Karte weiterhin bereit sein. Für eigene laufende Arbeit ist die gezielte Auskunft maßgeblich.

Bei einer Gerätesperre liefert der Dienst für 21 bis 24 Code 4. Keine Rechnung neu beginnen. Die Berechnung kann bei einer abgewiesenen 24 bereits begonnen haben. Eigene Arbeit kontrolliert anhalten und den Stillstand nachweisen. Ein laufender Auftrag kann gleichzeitig den Dienstzustand fehler und den Auftragsstatus laeuft haben. Das ist keine neue Ausführungserlaubnis.

- **24 mit Code 4 abgewiesen.** Das bewilligte Fenster ist weiterhin offen. Ohne erfolgreiche 24 lehnt der Dienst 25 mit Code 1 ab. Nach belegtem Stillstand den Auftrag mit 26 und der Ursprungssitzung abschließen. Für einen Abbruch ist der Ausgang 0. Den bewilligten Schritt nie wiederholen.
- **24 erfolgreich, danach fällt der Sensor aus.** Nach belegtem Stillstand kann 25 den Schritt oder 26 den Auftrag schließen. Beide Meldungen benötigen keine gültige Temperatur. Bei aktiver Sperre ist nur der Abbruch mit Ausgang 0 zulässig.
- **Antwort auf 24 verloren.** Die Annahme bleibt unklar. Keine Wiederholung aus der fehlenden Antwort ableiten. Die Kennung gezielt mit 20 prüfen und einen belegten Abschluss mit 26 nachmelden.

Der [separate Prüfstand](tests/blood/README.md) prüft unter anderem die abgewiesene Startbestätigung und den Wiederanlauf.

Die Prüfung erfolgt an den Aufrufgrenzen. Zwischen zwei Aufrufen kann sich der Hardwarezustand ändern. Die laufende Temperaturüberwachung, Prüfung der tatsächlichen Gerätewahl und der sichere Abbau im aufrufenden Programm bleiben erforderlich.

## Leitung und Fristen

Rust verwendet `gpuschlopf::tentakel::status_v1(client_id, auftrag_id)` mit u64 und Option<u64>. Die Funktion liest ohne Reservierung. Ein erfolgreicher CLI-Aufruf liefert dieselben Felder als JSON. Exit 0 bedeutet gültige Antwort, auch wenn der Dienst einen Fehlerzustand meldet. Bei Transport-, Format- oder Versionsfehlern liefert die CLI einen Fehlercode. Dann keine Freigabe ableiten.

Lokale Windows-Pipe im Benutzerkontext. Die UTF-8-Datei `%LOCALAPPDATA%\.gpuschlopf\adresse` enthält genau `gpuschlopf-` und Dezimalziffern. Nur diesen Namen unter `\\.\pipe\` öffnen. Keine Fernadresse. Kein Netzwerkprotokoll. Die IDs sind Zuordnungen, keine Geheimnisse oder Berechtigungsnachweise. Das Protokoll setzt kooperierende lokale Programme und ein vertrauenswürdiges Benutzerprofil voraus.

Jede Nachricht besteht aus genau 64 Byte, acht u64 in Little Endian. Ungenutzte Wörter der Anfrage mit null füllen. Jede Anfrage erhält genau eine Antwort. Ein einziger offener Aufruf je Leitung. Keine ungefragten Ereignisse. Eine Arbeitsleitung je angenommenem Auftrag. Status kann eine eigene Leitung nutzen. Protokoll 3 und 4 bleiben getrennt. Keine automatische Rückstufung.

- Gruß `[0,5,1,0,0,0,0,0]`. Erwartet `[0,5,Generation,Sitzung,1,0,0,0]`. API-Version 1.0.0, die letzten beiden Versionsbestandteile sind hier null. Dieser Stand verlangt exakte Übereinstimmung. Unbekannte Versionen ablehnen.
- Der Rust-Adapter begrenzt den vollständigen Statusabruf auf drei Sekunden einschließlich Verbindungsaufbau. An einer bestehenden Leitung gilt die Dreisekundenfrist je Austausch. Abgelaufene Leitungen verwerfen. Ein blockierter Systemaufruf im Hintergrund kann noch bis zum Pipe-Ende weiterlaufen. Nach Timeout keine neuen Aufträge aus der fehlenden Antwort ableiten.
- Client und Auftrag sind jeweils positive u64. Die Kombination dauerhaft eindeutig halten. JSON kodiert beide als dezimale Zeichenketten. Vor der ersten Sendung die Zuordnung einschließlich der ursprünglichen Sitzung dauerhaft sichern. Sitzungswechsel, Antwortreihenfolge und Anzeige verarbeitet der Client. Eine späte Abschlussmeldung gehört ausschließlich zur ursprünglichen Kombination.
- Status ab Empfang 5000 ms gültig, mit monotoner Uhr messen. Keine Verlängerung bei Timeout. Bei unklarer eigener Arbeit ist sofort zu sperren. Die 30-Sekunden-Anzeigefrist bei allgemeiner Einschränkung liegt beim Client. Die API enthält keinen periodischen Abruf.

## Nachrichten

C bezeichnet den Client, A den Auftrag. Alle unten fehlenden Wörter sind null. Der Rust-Aufruf lautet `Leitung::verbinden(&gpuschlopf::home()?)?` und danach `leitung.aufruf([…])?`. Die ursprüngliche Sitzung steht in `leitung.sitzung`.

| Anfrage | Wirkung bei Antwortcode 0 |
|---|---|
| 20 C A | Lesen. A gleich 0 fragt die allgemeine Betriebsfähigkeit ab. |
| 21 C A Modell MiB1 MiB2 MiB3 Takt | Reserviert genau einen Platz. Modell ist eine stabile technische u64 ungleich 0. Bis zu drei nach Wunsch geordnete Größen, erste positiv. Takt 0 bis 300000 ms für die bestehende Druckregel. Antwort [0, PCI, MiB, Auswahlindex ab 0, UUID hoch, UUID tief, freier Speicher vor Zusage, 0]. |
| 22 C A PID | Eigenen Prozess registrieren. Antwortwort 1 enthält die Prozessstartzeit des Betriebssystems. Ersetzen nur vor Arbeit oder zwischen Schritten nach belegtem Ende des alten Prozessbaums. |
| 23 C A Schritt Wunsch Mindestzeit | Exklusive Zeit für diesen Schritt in ms. Ab 1 lückenlos aufsteigend. Mindestzeit positiv bis min(Wunsch,180000). Antwortwort 1 ist die gewährte Dauer, Wort 2 das interne Budgetende. Es gilt die Dauer. |
| 24 C A Schritt | Client bestätigt den tatsächlich gestarteten Rechenschritt. Erst diese Bestätigung mit lebendem Modellprozess führt zum Laufstatus. |
| 25 C A Schritt | Mit 24 bestätigten Schritt nach tatsächlichem Stillstand schließen. Wort 1 enthält verbuchte Dauer. Erst jetzt darf der nächste Schritt folgen. |
| 26 C A Ausgang Ursprungssitzung | Abschluss nach Ende der Rechenarbeit. 0 abgebrochen, 1 beendet ohne Ergebnis, 2 beendet mit lokal gesichertem Ergebnis. Schließt auch ein noch offenes Zeitfenster. Bei unklarem Ausgang nach Leitungsverlust darf der ursprüngliche Client den belegten Abschluss mit derselben Sitzung nachmelden. Identische Abschlussmeldung bleibt wirkungslos, Widerspruch wird abgelehnt. |
| 27 C A | Eine noch unbekannte Kennung ausdrücklich und dauerhaft gegen spätere Annahme sperren. Schreibender Aufruf, keine Statusprobe. Bei bereits bekannter Kennung gezielt nachlesen. |

Antwortwort 0 hat die Codes 0 Erfolg, 1 ungültig, 2 belegt, 3 Pause mit Wartezeit in Wort 1, 4 Vorrang, Kühlung oder Gerätesperre, 5 Kennung existiert oder keine passende aktive Zuordnung. Nur eine erfolgreiche 21 erteilt den Platz. Eine definitive Platzabsage verbraucht die Kennung. Abgelehnte Zeitanfragen dürfen nach Wartezeit mit derselben Schrittnummer erneut gestellt werden. Ein erfolgreich bewilligter Schritt darf nie erneut gestartet werden.

## Berechtigung und Beendigung

1. Auftrag und Sitzung sichern. Platz anfragen. Die 128-Bit-UUID aus beiden Hälften als 32 Hexziffern mit Gruppen 8-4-4-4-12 und Präfix GPU- an CUDA_VISIBLE_DEVICES übergeben. Abweichende Karte sperrt die Ausführung.
2. Eigenen Modellprozess zunächst ohne Rechenarbeit bereitstellen. Vor bestätigter 22 keine GPU-Nutzung. Der Client muss einen unbestätigt gebliebenen Prozess kontrolliert abbauen. Die Verantwortung für einen lokal gestarteten, nie registrierten Prozess bleibt beim Client.
3. Nur eine erfolgreiche 23 berechtigt zu einem einzigen Schritt. Die Zeit konservativ ab Anfrage messen. Vorbereitende Modellprobe und sonstige GPU-Arbeit einschließen. Nach Beginn 24 bestätigen. Auf Fristablauf oder Verbindungsverlust keine weiteren Schritte starten. GpuSchlopf erzwingt keinen Prozessabbruch.
4. Stillstand bestätigen, Ergebnis lokal sichern, 25 beziehungsweise 26 senden und Modellprozess kontrolliert beenden. Ressourcen bleiben bis zum nachgewiesenen Prozessende gebunden. Der Dienst startet keine fachliche Wiederholung.
5. Bei unklarer Annahme zuerst 20 mit A lesen. Unbekannt beweist keine Nichtannahme. 27 kann das Rennen gegen eine verspätete 21 atomar entscheiden. Danach erneut lesen. Nie den allgemeinen Status zur Freigabe eines eigenen Auftrags verwenden.

## Antwort auf 20

Die acht Wörter sind Code, Zustand, Grund, Gültigkeit in ms, Auftragsstatus, Ressourcen frei, Ergebnis verfügbar und zuletzt gewährter Schritt. Der Adapter ergänzt API, Version und die IDs aus dem genau zugeordneten Aufruf. Bei Zeitüberschreitung wird die Leitung für weitere Antworten gesperrt.

| Feld | Kodierung |
|---|---|
| zustand | 1 bereit, 2 laeuft, 3 eingeschraenkt, 4 fehler |
| grund | 1 funktionspruefung_ok, 2 belegt, 3 keine_karte, 4 wartet, 5 eigener_auftrag, 6 annahme_unklar, 7 freigabe_offen |
| auftragsstatus | 0 null, 1 nicht_angenommen, 2 wartet, 3 laeuft, 4 abgeschlossen, 5 abgebrochen, 6 unbekannt |
| ressourcen_frei und ergebnis_verfuegbar | 0 false, 1 true, 2 null für unbekannt oder ohne Auftragsbezug |

Eine frische Messung prüft die technische Betriebsfähigkeit anhand verfügbarer Karten, Kennung, Speicher und Temperaturgrenze. Das ist kein Inferenznachweis und keine Zusage für eine konkrete Größe. Bei allgemeiner Prüfung gibt es keinen blauen Zustand für fremde Arbeit. Ein belegter Prozess kann nach erfolgreichem Abschluss weiter Ressourcen binden. Bei unbekannter Ergebnislage oder fehlender Freigabe bleibt ein Ersatzstart gesperrt. Bewusst deaktiviert ist ein lokaler Bedienzustand.

## Aufwand der Geräteprüfung

Bei jeder Dienstmessung entfallen ab r19 die drei ausschließlich für die Anzeige benötigten Abfragen von Leistungsaufnahme, PCIe-Generation und Linkbreite. Die ausführliche Hardwarediagnose liest sie weiterhin. PCI-Adresse, UUID, Speicher, Temperatur, Last und Bildschirmbelegung werden wie in r18 geprüft. Es gibt keinen zusätzlichen Zeittakt oder verlängerten Zwischenspeicher.

## Wiederanlauf und Daten

Unter `%LOCALAPPDATA%\.gpuschlopf` verbleiben Dienstadresse und gemeinsame Betriebsbücher. Das Auftragsbuch `tentakel-v1.log` enthält fortlaufende 64-Byte-Sätze mit Prüfsumme. `tentakel-v1.stand` sichert die bestätigte Mindestlänge. Bei jeder dauerhaften Änderung werden beide vor der Antwort synchronisiert. r19 sichert die Kennung und jede neue Schrittnummer vor der Zusage 23. Die Startbestätigung 24 und das Schrittende 25 aktualisieren den Leitungszustand im Arbeitsspeicher. Die Zeitabrechnung und das Platzbuch bleiben erhalten. Nach einem Neustart ohne Abschluss 26 ist der Auftragsausgang in allen drei Phasen unbekannt. Die erneute Ausführung bleibt gesperrt. Der endgültige Abschluss, die Nichtannahme und der Leitungsverlust werden weiterhin dauerhaft vermerkt. Die Kennungen verfallen nicht. Mit der Zahl der Ereignisse wachsen Datei und Startaufwand. Beschädigte Sätze, fehlendes bekanntes Buch oder Kürzung unter den bestätigten Stand verhindern den Start. Keine Dateien einzeln löschen oder durch ältere Kopien ersetzen. Bei Verlust des gesamten Profils fehlt auch die Wiedererkennung. Die Garantie setzt denselben erhaltenen Datenbestand voraus.

Ohne jemals gewährtes Rechenfenster wird eine verwaiste Reservierung als abgebrochen geführt. Nach möglichem Rechenbeginn bleibt das Ergebnis bis zum belegten Abschluss unbekannt. Die Freigabe des Platzes ist davon getrennt. Der Client muss bei jeder Wiederaufnahme auch den eigenen Abbauzustand prüfen. Technisch unbekannte Fälle bleiben gesperrt. Bei Wiederherstellung nur einen konsistenten, im Stillstand gesicherten Gesamtbestand verwenden.
