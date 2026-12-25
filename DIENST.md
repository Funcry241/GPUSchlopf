# r5 · Steuerleitung
Mit tools.cmd lokal bauen und target\release\gpuschlopf.exe --dienst einmal pro Benutzer starten. Ohne Argument bleibt die r4-Diagnose separat. Ihre Vormerkungen sind reine Sitzungsbeispiele. Der Dienst wartet im Leerlauf ohne Takt. Ein Sensorbesitzer hält NVML offen. Rust-Projekte verbinden sich mit Client::connect(&home()?) und lesen snapshot() ohne IPC. refresh() fordert eine neue Messung an. Nach Verbindungsfehler neu verbinden, alte Abbildung verwerfen. Ein Zeitstempel allein beweist keine Lebenszeichen. Im Fehlerfall lokal auf der CPU fortfahren.

Protokoll 1 nutzt 64 Byte little endian pro Nachricht, lokales Benutzerverzeichnis, Windows Named Pipe und eine nur lesend geöffnete Abbildung je Client. Nur für kooperierende lokale Projekte im selben Vertrauensbereich. Die PCI-Kennung enthält die hexadezimalen Ziffern ohne Trennzeichen. Last 101 bedeutet unbekannt. Ab r10 liefert NVML die Anzeigeaktivität. Bei fehlender Information gilt die größere Reserve. Höchstens zehn GPUs.

## r6 · Protokoll 2
Je Verbindung eine Zusage. reserve(PCI, MiB, Modellnummer, verfügbares Prozessbudget in MiB) liefert Status 0 bei Erfolg. Die Karte behält 1024 MiB für die Anzeige oder 256 MiB ohne aktive Anzeige. Erst nach vollständiger eigener Allokation occupied() melden. Bei ausreichender Bestätigung durch den Treiber entfällt der zusätzliche Abzug. warm() behält den Speicher. release() erst nach tatsächlicher Freigabe aufrufen.

Bei Verbindungsabbruch hält die Rust-Bibliothek die Sperre einer aktiven Zusage bis zum Prozessende. Der Dienst liest die Zusagen beim Neustart wieder ein. Diese ursprüngliche Regel wird durch die unten beschriebene Wiederaufnahme in r10 ersetzt. Dies ist ein kooperatives Protokoll ohne Schutz gegen falsche Verbrauchsmeldungen oder Stromausfall. Beschädigte Einträge stoppen den Dienst.

## r7 · Planung
request(Job) wählt mit bus=0 automatisch oder respektiert eine feste PCI-Kennung. Modellnummern müssen projektübergreifend eindeutig sein. Status 1 bedeutet abgelehnt, 2 wartet. Dieselbe Anfrage bei nächster Gelegenheit erneuern oder cancel() senden. Nach 30 Sekunden ohne Erneuerung verfällt der Platz. Es gibt keinen Abfragetakt im Dienst. Interaktiv vor Hintergrund, bei gleicher Priorität geladene Modelle zuerst. Nach 16 Zusagen derselben Modellnummer erhält ein anderes passendes Modell Vorrang. Hintergrundaufträge bevorzugen bei gleicher Modellverfügbarkeit die Tesla. Das Modell verbleibt beim Projekt. Ohne gemeinsamen Modellprozess ist die Modellnummer nur ein Hinweis auf mögliche Wiederverwendung.

## r8 · Schlafzeiten
duration_ms reserviert 1 bis 180000 ms. Status 3 bedeutet Pause. Antwortwort 4 enthält bei Zusage die exklusive Endzeit in Unix-Millisekunden. Vor diesem Zeitpunkt muss das Projekt selbst anhalten. Nach warm() setzt resume(ms) nur bei freiem Budget fort. Der Dienst unterbricht keine fremden Prozesse. reserve() ist die Kurzform für 1000 ms. Dasselbe Modell erhält auf beiden Karten zusammen 180 s Grundbudget je gleitenden 600 s, mit der unten beschriebenen Ausnahme. warm() schließt das Fenster zur gemessenen Zeit, mindestens 1 ms. Eine Verkürzung darf gemeinsam mit der nächsten Buchung geschrieben werden. Bei Dienstabbruch davor bleibt das volle Fenster gebucht. Zeitfenster desselben Modells überlappen nicht. Das lokale Zeitbuch wird vor Zusage ergänzt. Die absolute Endzeit dient dem Client zur Orientierung. Für eigene Haltepunkte zusätzlich eine monotone Uhr verwenden. Inaktive Modelle werden nie selbständig geweckt.

## r9 · Erste Projektanbindung (ab r16 entfernt)
Das Beispiel papier ist entfernt. Es bildete die Modellnummer aus dem Namen und teilte das Zeitbudget deshalb nicht mit Protokoll 4. DepotSchlopf nutzt Protokoll 4. Externe Zusagen, die papier früher hinterlassen hat, bleiben wie unten beschrieben gesperrt.

## r10 · Messung, Stapel und Kartenwahl
batch(job, anzahl) gibt einem Projekt eine gemeinsame Zusage für einen Stapel. Speicher und Zeit gelten für den gesamten Stapel. Das Projekt führt ihn selbst aus. Antwortwort 5 bestätigt die Anzahl. ram_ready(modell, MiB) meldet die Bereitschaft im Hauptspeicher bis zur Abmeldung mit 0 oder zum Verbindungsende. ram_mib(modell) liefert die größte Meldung. Keine automatische RAM-Belegung, keine Weitergabe von Speicheradressen, kein Vorausladen.

finish(dauer) gibt wie release() nach dem Entladen frei und meldet die gemessene Dauer. Bei gleichartigen Aufgaben, gleicher Modellnummer und Stapelgröße nutzt der Dienst nach drei gültigen Messungen je Karte den exponentiell geglätteten Mittelwert mit 25 Prozent Gewicht für die jüngste Beobachtung. Angaben in Antwortwort 6 sind Mikrosekunden, 0 bedeutet keine belastbare Schätzung. Die Werte gelten je Dienstlauf. Modellverfügbarkeit und Schutz des Bildschirms bei Hintergrundarbeit haben Vorrang. Karten mit höherer Last erhalten einen Zuschlag. Die Bibliothek führt keine künstlichen Probeaufträge aus.

Die lokale Probe unterscheidet den Lesezugriff auf vorhandene Daten von einer neuen Treiberabfrage. Beide haben verschiedene Aktualität. Der Planungstest misst nur die Auswahl. Die Zusageprobe enthält auch den Weg durch Pipe, Speicherbuch und gegebenenfalls Sensorabfrage. Sie nutzt synthetische Modellnummern ohne Modellberechnung. Zielverfehlungen werden ausgewiesen. Für einen Anwendungsvergleich müssen dieselben echten Belege und Modelle mit derselben Ausgabemethode verwendet werden.

## r10 · Wiederaufnahme, Protokoll 3

Für request und batch muss die Bibliothek im belegenden Prozess laufen. Seine Dateisperre bleibt bei Verbindungsverlust bis zum Prozessende bestehen. Erst nach Sperrende und vor einer neuen Sensormessung räumt der Dienst diese Zusagen auf. Die frühere freie Speichermenge ist kein Freigabekriterium mehr. Als belegt bestätigter Speicher wird auch nach dem Neustart nicht erneut vom aktuellen Treiberwert abgezogen. Auslagerung durch Windows muss mit dem Budget des tatsächlich rechnenden Prozesses geprüft werden.

Bei einem separaten Modellprozess immer external verwenden, besser Protokoll 4. Bricht ein externer Lauf ab, bleibt die unklare externe Zusage auch nach einem Neustart gesperrt. Es gibt noch keine automatische Wiederanmeldung oder Entsperrung externer Prozesse. Keinen weiteren Adapterlauf als Nachweis der Freigabe verwenden. GPUSchlopf delegiert die Pflege seiner eigenen Modelle nicht an DepotSchlopf.

Intern gilt die monotone Prozesszeit. Beim Start setzt der Dienst am letzten gebuchten Beginn oder späteren Nachtrag an. Die Pause während eines Neustarts gibt kein Zeitguthaben. Verspätete Endmeldungen verlängern die Buchung. Jede offene Zusage sperrt das Modell für andere Clients, auch nach Ablauf der Frist. Der Dienst schreibt vor der Antwort vollständige Datensätze direkt in zwei offene Dateien. Es gibt keinen Schreibpuffer im Programm. Der Betriebssystemcache bleibt aktiv. Das schützt beim Abbruch einzelner Prozesse. Gegen Stromausfall oder Betriebssystemabsturz besteht keine Haltbarkeitsgarantie. Unvollständige letzte Datensätze werden beim Start verworfen. Der Dienst verdichtet das Speicherbuch beim Neustart und synchronisiert es vor dem Austausch. Die Zeitdatei wächst mit jeder Buchung. Zeitkritische Projekte sollen zusammengehörige Kurzaufträge in einem Stapel anmelden.

Antwortwort 7 einer Neuzusage misst den Aufwand für die beiden gesicherten Schreibvorgänge in Nanosekunden. Die Probe ermittelt die Restzeit für jeden einzelnen Aufruf vor der Perzentilbildung. Zusätzlich misst der Release-Test warme_zusage mit simuliertem Speicher die Reaktivierung eines bereits belegten Modells einschließlich Zeitbuch. Die daraus abgeleiteten Stapelgrößen bei Neuzusagen sind rechnerische Richtwerte und keine Messung der Modellleistung.

## r11 · Direkte Buchung

Der lesende Pipe-Thread bearbeitet Anfragen unter einer einzigen exklusiven Sperre. Nur für eine neue Sensormessung geht die Anfrage an den NVML-Thread. Während der Treiber arbeitet, ist das Buch zugänglich. Kein Thread hält die Sperre während einer Pipe-Übertragung. Warm und resume ändern keine Felder des Lagebilds. Für sie entfällt die erneute Veröffentlichung. Protokoll 3 und die Absturzregeln bleiben erhalten.

## Protokoll 4 · getrennter Modellprozess (DepotSchlopf mit Ollama)

Vier Aufrufe in src/leitung.rs, nur std, ohne unsafe und ohne neue Abhängigkeit. Die Datei wird wortgleich in das Projekt kopiert. Protokoll 3 bleibt unverändert.

| Aufruf | Rahmen | Antwort bei Status 0 |
|---|---|---|
| anfragen | 10, PCI oder 0, bis zu drei Größen in MiB nach Vorliebe | PCI, MiB, Index der Größe, Gerätekennung in zwei Worten |
| besitzer | 11, PID des Modellprozesses | Startzeit des Prozesses |
| rechnen | 12, Modellnummer, Wunsch in ms, Mindestzeit in ms | gewährte ms, Ende in interner Dienstzeit (keine Unix-Zeit, nur zur Fehlersuche) |
| fertig | 13 | berechnete ms |

Status 1 falsche Reihenfolge, 2 belegt, 3 Pause mit Wartezeit in ms, 4 Karte räumen (Vorrang oder Kühlpause). Rahmen 14 meldet intern das Prozessende. Status 2 bei anfragen heißt auch: Gerade passt keine Karte, etwa weil der Treiber keine Gerätekennung oder keinen Speicherwert liefert oder die Größe die Karte übersteigt. Ein Projekt fragt deshalb erst beim nächsten regulären Anlass erneut und nicht in einer Schleife.

- Speicher gilt je Lauf, Rechenzeit je Schritt. Laden, Prüfen und Pausen zwischen den Schritten verbrauchen keine Rechenzeit, sofern sie außerhalb von rechnen und fertig liegen.
- Vor jedem Schritt bucht der Dienst die volle gewährte Zeit. fertig ersetzt sie durch die gemessene Dauer. Für Zusatzzeit siehe r13. Der Dienst kürzt den Wunsch auf die Restzeit und lehnt unterhalb der Mindestzeit mit genauer Wartezeit ab.
- Ohne gemeldeten Modellprozess gibt es keine Rechenzeit. Stirbt der Client vorher, ist deshalb nichts geladen und der Platz sofort frei. Danach gilt allein das vom Dienst geprüfte Ende der Prozessgruppe. Eine eigene Rückgabe entfällt, Trennen genügt.
- Ohne fertig läuft die Zeit bis zum Prozessende weiter und sperrt das Modell, auch über einen Neustart des Dienstes hinweg.
- Die Modellnummer stammt aus dem SHA-256 des Modells, nicht aus dem Namen. DepotSchlopf wechselt seine Aliasnamen beim Update, der Name wäre keine stabile Kennung. Die Modellpflege bleibt beim jeweiligen Projekt.
- Der Platz bleibt während des Laufs vollständig abgezogen, auch wenn der Treiber das geladene Modell bereits zählt. Das ist vorsichtig und kann kleine Aufträge auf derselben Karte bis zum Laufende aufhalten.

### r13 · Freie Karten und Prozessgruppen

- Vor Zusagen prüft der Dienst Messwerte mit 250 ms Cache. Bei einer Warm- oder Fertigmeldung nach 210 ms beginnt die nächste Abfrage im Hintergrund. Ohne Arbeit läuft kein Takt. Ab 70 °C gibt es kein neues Paket. Unter 70 °C ist die Karte wieder wählbar. Laufende Arbeit endet am vereinbarten Prüfpunkt. Es gibt keine laufende Temperaturüberwachung oder erzwungene Abschaltung.
- Ohne Temperatur gilt das Grundbudget. Mit Temperatur unter 70 °C, ohne weiteren Platzinhaber und ohne gemeldeten Bedarf auf der Karte darf ein Modell in Paketen bis 20 s weiterrechnen. Die Buchungen mit Stern im Zeitbuch zählen auch nach Neustart. Für Protokoll 4 muss die Mindestdauer in das Paket passen. Der Entwurf für DepotSchlopf mit 30 s Mindestzeit kann die Zusatzpakete bei langen Anfragen noch nicht verwenden.
- Nach einer erfolglosen Platzsuche merkt sich der Dienst pro geeigneter belegter Karte 30 s lang den Bedarf, auch wenn der fragende Client sich trennt. Eine erfolgreiche Platzsuche auf der Karte löscht diesen Hinweis. Das ist keine garantierte Reihenfolge. Protokoll 3 führt seine Warteliste weiter. Bei Status 3 von resume das Modell entladen und danach release senden. Bei Pause oder Vorrang in Protokoll 4 den Modellserver samt Runnern beenden und die Verbindung schließen. Ein passiver Client ohne weiteren Aufruf kann Speicher behalten.
- Unter Windows den eigenen Server vor dem ersten Modellstart anmelden. GPUSchlopf ordnet ihn einem Windows-Job zu und prüft bereits laufende direkte Kinder. Bei einem Kind außerhalb des Jobs scheitert die Anmeldung. Der Server hält einen Abfragegriff für die Wiederaufnahme. Der Dienst wartet ereignisgesteuert auf Mitglieder und prüft die aktive Prozesszahl. Ein fehlender Job beim Wiederanlauf sperrt die Buchung zur manuellen Klärung. Linux dient nur für Logiktests mit Einzelprozessen.
- Vor dem Wechsel von r12 alle alten Modellprozesse und Clients regulär beenden und Plätze räumen. r12 kennt die neuen Zusatzbuchungen nicht. Für Rückkehr zu r12 getrennten Datenbestand verwenden.

### r12 · Prüfung und Wiederanlauf

Nach der Versionsaushandlung akzeptiert der Dienst nur die Aufrufe der jeweiligen Version. Nur der Dienst selbst kann das Ende eines Prozesses melden. Eine bereits geladene Karte und das Zeitbudget sind getrennt. Auch beim Wechsel zwischen Karten kann immer nur ein Projekt mit derselben Modellkennung rechnen.

Jeder bestätigte Zustandswechsel eines Modellprozesses steht in einem vollständigen 64-Byte-Eintrag im offenen Platzbuch. Bei Neustart übernimmt der Dienst den letzten vollständigen Stand je Platz, verwirft einen unvollständigen letzten Schreibvorgang und verkürzt das Buch auf die noch offenen Einträge. Wie beim Speicherbuch bleibt der Betriebssystemcache aktiv. Das schützt gegen den Abbruch des Prozesses. Ein Stromausfall ist nicht abgedeckt. Bei der Wiederaufnahme offener Zeitfenster wird eine korrekte Systemuhr vorausgesetzt.

Die erste verkürzte Zeitbuchung verändert das Format des Zeitbuchs. Vor einer Rückkehr zu r11 oder älter alle Modellprozesse beenden und den Datenbestand getrennt sichern. Frühere Versionen können die verkürzte Buchung nicht lesen und kennen die neuen Plätze nicht.

## r14

### Konkurrenz und Haltezeit

Protokoll 4, Aufruf 10 akzeptiert optional in Wort 5 die Modellkennung und in Wort 6 die Projektkennung (Zählung ab 0). Platz::anfragen_fuer(heim, groessen, modell, projekt) bei jedem Versuch mit demselben Paar aufrufen. Pro Paar höchstens eine offene Anfrage. Diese Kennungen dienen der Warteliste. Für das Zeitbuch ist weiterhin das tatsächlich verwendete Modell aus rechnen maßgeblich. Platz::anfragen übermittelt jetzt die Prozessnummer als Projekt. Ältere Clients ohne beide Angaben lassen sich nur über ihre größte angefragte Speichergröße unterscheiden. Bei zwei konkurrierenden Projekten müssen beide die neue leitung.rs und unterschiedliche Kennungen verwenden. Sonst kann das zweite Projekt weiter leer ausgehen. Die neuen Identitäten sind erst nach Aktualisierung der jeweiligen Projektkopie von leitung.rs verfügbar.

Nach erfolgloser Suche merkt der Dienst den Platzbedarf für eine geeignete Karte vor. Bis zu 1024 offene Anfragen bleiben in Eingangsreihenfolge. Wiederholungen erneuern den eigenen Eintrag. Mit Modellkennung gilt er 65 s, sonst 30 s. Das erlaubt Wiederholungen nach einer Minute, kann bei ausgebliebener Wiederholung aber einen freien Platz so lange blockieren. Bei erfolgreicher Zuteilung entfällt nur der eigene Eintrag. Verbindungsabbrüche nach einer Ablehnung behalten die Reihenfolge. Die Liste gilt je Dienstlauf.

Nach Serveranmeldung und erster Rechenzusage schützt eine Haltezeit vor sofortiger Verdrängung durch andere Platzanfragen. Sie beträgt das Fünffache der Zeit zwischen Anmeldung und erster Zusage, mindestens 20 s und höchstens 180 s. Dieser Abstand ist ein Näherungswert. Zeitbudget, Temperatur und eiliger Bedarf aus Protokoll 3 bleiben vorrangig. Bei bekannter Temperatur und einer Mindestdauer bis 20 s begrenzt der Dienst auch das Grundpaket auf 20 s. Ein Client mit längerer Mindestdauer kann weiterhin ein längeres Grundpaket erhalten. Zusatzpakete setzen weiterhin eine Mindestdauer bis 20 s voraus. Die Karte wird nur an Schrittgrenzen geprüft.

### Wiederanlauf und Beobachtung

Bei der Registrierung merkt sich der Dienst die Windows-Sitzungsnummer und die Anmeldezeit des überprüften Modellprozesses. Er prüft sie nach einem Dienstneustart nur, wenn der Job nicht mehr geöffnet werden kann und der Prozess nachweislich beendet ist. Eine neue Anmeldung unter derselben Nummer oder eine von Windows ausdrücklich als nicht mehr vorhanden gemeldete Sitzung erlaubt die Freigabe. Eine getrennte Verbindung genügt dafür nicht. Bei Sitzung 0, fehlenden oder beschädigten Nachweisen und unklaren Abfragen bleibt der Platz gesperrt. Frühere Buchungen ohne Sitzungsnachweis vor dem Wechsel regulär räumen. Die Tests simulieren wechselnde Anmeldezeiten. Ein realer Rechnerneustart steht noch aus.

Protokoll 3, Aufruf 15 mit PCI in Wort 1 liest die Bilanz seit Dienststart. Antwortworte 0 bis 7 enthalten Status, PCI, erfolgreiche Rechenzusagen, Wechsel zwischen Modellkennungen, Zahl gültiger Lastwerte, Summe dieser Prozentwerte, zugesagte Zusatzzeit in ms und ein reserviertes Wort. Die Zähler werden nur bei vorhandenen Sensorergebnissen oder Zusagen aktualisiert. Kein zusätzlicher Treiberaufruf. Wechsel zählen Modellkennungen aufeinanderfolgender Zusagen. Tatsächliche Ladevorgänge, Inferenzdauer und über die Zeit gemittelte Auslastung sind damit nicht belegt.

### Angekündigter Wiederholungsversuch

Platz::anfragen_mit_takt nimmt zusätzlich die Zeit bis zur nächsten eigenen Anfrage entgegen. Bei Modell- und Projektkennung ungleich null kann Wort 7 von Aufruf 10 dafür 1 bis 300000 ms enthalten. Null behält die normale Gültigkeit. Ein abgelehnter Wunsch mit Termin wirkt frühestens 20 s vor dem nächsten Versuch und verfällt 5 s danach. Vorher darf ein anderes Projekt die Karte nutzen. Weder Timer noch selbständige Wiederholung. Bei einem noch laufenden langen Paket oder verzögertem Entladen kann der Termin verpasst werden. Die Stundensimulation misst fertige 20-s-Pakete, keine inhaltlich geprüften Depot-Belege.

Auf geöffneter Leitung ergibt eine unterbrochene Begrüßung Verloren und eine falsche Version Ungueltig. Der gewählte Index muss im Angebot liegen, die bestätigte Größe zum Index passen und die Gerätekennung vorhanden sein. Pause enthält die Dauer. Die Umsetzung einer Wiederanfrage und die Auswertung einer vollständigen Modellantwort bleiben beim Projekt.

## r15

Für den Windows-Nachweis prüft die CI zusätzlich die nicht vorhandene Sitzung 0x7fff_fff0. Die Anfragen auf der geöffneten Leitung nutzen denselben Einstieg wie die Testgegenstelle. Beim Übernehmen der unveränderten Datei src/leitung.rs müssen Testgegenstellen Platz::ueber(leitung, groessen, 0, 0, 0) aufrufen. Die drei letzten Werte sind Modell, Projekt und Zeit bis zum nächsten Versuch in Millisekunden. Am Drahtformat und an Platz::anfragen ändert sich nichts.

## r16 · Start durch ein Projekt

Ein Projekt darf `gpuschlopf.exe --dienst` selbst starten, ohne Konsolenfenster und außerhalb seiner eigenen Prozessgruppe, damit der Dienst das Projekt überlebt. Bereit ist der Dienst, sobald `anfragen` eine andere Antwort als „fehlt“ gibt. Fehlermeldungen gehen auf stderr. Der Rückgabewert sagt, ob ein neuer Start hilft:

| Wert | Bedeutung | Neuer Start |
|---|---|---|
| 1 | Betrieb abgebrochen, etwa durch einen Schreibfehler | ja, mit wachsender Pause |
| 2 | keine nutzbare NVIDIA-Karte oder kein Treiber | nein, erst nach Treiber- oder Hardwarewechsel |
| 3 | läuft bereits | nicht nötig |
| 4 | Start gescheitert: Datenbestand, Rechte oder Pipe | nein, stderr anzeigen und klären lassen |

Ein Abbruch durch panic hat einen anderen Rückgabewert und gilt wie 1. Ein einzelner Client kann den Dienst nicht mehr anhalten. Rahmen mit falschen Werten oder ohne Sperrdatei werden abgelehnt. Nur Fehler beim Schreiben der Bücher halten ihn an.

### Modellprozesse in der Bilanz

`--bilanz` zeigt zusätzlich die seit Dienststart bestätigten Speicherplätze,
Prozessanmeldungen, Rechenzusagen und Abschlüsse aller Protokoll-4-Clients.
Ein Platz kann mehrere Rechenschritte haben. Eine Zusage belegt noch keine
Modellantwort. Bei Ablehnungen steht der letzte Grund unter den Summen.
Nur eine gestiegene Ablehnungszahl belegt eine neue Ablehnung. Bei parallelen
Clients ist keine Zuordnung zu einem einzelnen Projekt möglich. Verbindungen,
die vor einer Entscheidung abbrechen, erscheinen nicht als Ablehnung.

Protokoll 3, Aufruf 16, liefert Status, vier Erfolgszähler in der Reihenfolge
10 bis 13, Ablehnungszahl, zuletzt abgelehnten Aufruf und Grund. Ältere
Dienste kennen diesen optionalen Aufruf nicht. Die Antwort an Modellclients
bleibt unverändert. Die Zähler liegen nur im Arbeitsspeicher. Das Auslesen
startet weder eine Treibermessung noch ein Modell.

### r18 · Windows-Ereigniskanal für Protokoll 3

Client und Dienst signalisieren ihre Unterstützung über das dritte Wort im
Gruß und das fünfte Wort in der Antwort (0x475055180002). Die beiden folgenden
Worte enthalten die gemeinsame Objektkennung. Erst eine beidseitige Bestätigung
über die Pipe schaltet um. Scheitert der Aufbau vor der Umschaltung, handeln
beide Seiten die Pipe aus. Ohne gemeinsames Angebot läuft der alte Ablauf.

Jede Verbindung hat einen eigenen 64-Byte-Rahmen mit vorangestellter Folgenummer
und einem Zustandswort. Der Client prüft bei den kurzen Aufrufen 2, 4, 5 und 7
die Antwort bis zu 25 µs aktiv, beim Aufwecken (7) bis zu 50 µs. Danach wartet er auf das Ereignis. Ein atomarer
Wechsel entscheidet, ob ein Wecksignal nötig ist. Die übrigen Aufrufe warten sofort.
Bei Zusage und Freigabe sind bis zu 50 µs aktive Wartezeit vorgesehen,
bei Wiederaufnahme und Warmmeldung bis zu 75 µs. Das entspricht bei 100
Zyklen pro Sekunde bis zu 0,75 Prozent eines Kerns ohne Betriebssystemkosten.
Beim Ereigniskanal fordert resume mit Wort 7 gleich 1 die Dauer im Dienst an.
Antwortwort 7 liefert bei Erfolg die Nanosekunden vom gelesenen Rahmen
bis vor die Rückgabe, inklusive Sperren, Buchung und ggf. Sensorwartezeit.
Die Probe zieht diese Dauer für jede Anfrage einzeln von der Gesamtdauer ab.
Der Rest enthält Clientarbeit, Transport und Wartezeiten an den Übergängen.
Die Gegenseite prüft die Nummer nach jedem Wecken. Es gibt höchstens eine offene
Anfrage. Die Pipe bleibt als unabhängige Abbruchmeldung offen. Ein zusätzlicher
Thread pro aktiver Verbindung wartet ohne Abfragetakt. Bei ausbleibender Antwort
nach drei Sekunden oder falscher Folge wird die Verbindung unbrauchbar.
Unklare Anfragen werden nie automatisch wiederholt. Bei unklarer Zusage bleibt
die Prozesssperre wie bisher erhalten. Die Freigabe erfordert weiter die bestätigte
Buchung. Die alte Leitung für getrennte Modellprozesse bleibt unverändert.

Das Zeitbuch reserviert in r18 bei Bedarf 16 KiB durch einen Nullblock.
Jede Buchung wird weiterhin separat und vor der Antwort geschrieben.
Ein unvollständiges Ende ohne Zeilenumbruch wird wie in r17 verworfen.
Das gilt auch für den Nullrest nach einem Prozessabbruch. Beim regulären
Schließen wird der ungenutzte Rest gekürzt. Diese Zusage bezieht sich auf
Dienstabbrüche. Sie garantiert keine Speicherung bei Stromausfall.
