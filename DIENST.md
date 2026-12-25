# r5 · Steuerleitung
Mit tools.cmd lokal bauen und target\release\gpuschlopf.exe --dienst einmal pro Benutzer starten. Ohne Argument bleibt die r4-Diagnose separat. Ihre Vormerkungen sind reine Sitzungsbeispiele. Der Dienst wartet im Leerlauf ohne Takt. Ein Sensorbesitzer hält NVML offen. Rust-Projekte verbinden sich mit Client::connect(&home()?) und lesen snapshot() ohne IPC. refresh() fordert eine neue Messung an. Nach Verbindungsfehler neu verbinden, alte Abbildung verwerfen. Ein Zeitstempel allein beweist keine Lebenszeichen. Im Fehlerfall lokal auf der CPU fortfahren.

Protokoll 1 nutzt 64 Byte little endian pro Nachricht, lokales Benutzerverzeichnis, Windows Named Pipe und eine nur lesend geöffnete Abbildung je Client. Nur für kooperierende lokale Projekte im selben Vertrauensbereich. Die PCI-Kennung enthält die hexadezimalen Ziffern ohne Trennzeichen. Last 101 bedeutet unbekannt. Die Anzeigevermutung ist für dieses Kartenpaar konservativ. Höchstens zehn GPUs.

## r6 · Protokoll 2
Je Verbindung eine Zusage. reserve(PCI, MiB, Modellnummer, verfügbares Prozessbudget in MiB) liefert Status 0 bei Erfolg. Die Karte behält 1024 MiB für die Anzeige oder 256 MiB auf Tesla. Erst nach vollständiger eigener Allokation occupied() melden. Bei ausreichender Bestätigung durch den Treiber entfällt der zusätzliche Abzug. warm() behält den Speicher. release() erst nach tatsächlicher Freigabe aufrufen.

Bei Verbindungsabbruch hält die Rust-Bibliothek die Sperre einer aktiven Zusage bis zum Prozessende. Der Dienst liest die Zusagen beim Neustart wieder ein. Unklare Zusagen bleiben bis zum Ende der Sperre und Rückkehr mindestens zum früheren freien Speicher gesperrt. Fremdbelegung kann die Freigabe verzögern. Dies ist ein kooperatives Protokoll ohne Schutz gegen falsche Verbrauchsmeldungen oder Stromausfall. Beschädigte Einträge stoppen den Dienst.

## r7 · Planung
request(Job) wählt mit bus=0 automatisch oder respektiert eine feste PCI-Kennung. Modellnummern müssen projektübergreifend eindeutig sein. Status 1 bedeutet abgelehnt, 2 wartet. Dieselbe Anfrage bei nächster Gelegenheit erneuern oder cancel() senden. Nach 30 Sekunden ohne Erneuerung verfällt der Platz. Es gibt keinen Abfragetakt im Dienst. Interaktiv vor Hintergrund, bei gleicher Priorität geladene Modelle zuerst. Nach 16 Zusagen derselben Modellnummer erhält ein anderes passendes Modell Vorrang. Hintergrundaufträge bevorzugen bei gleicher Modellverfügbarkeit die Tesla. Das Modell verbleibt beim Projekt. Ohne gemeinsamen Modellprozess ist die Modellnummer nur ein Hinweis auf mögliche Wiederverwendung.

## r8 · Schlafzeiten
duration_ms reserviert 1 bis 180000 ms. Status 3 bedeutet Pause. Antwortwort 4 enthält bei Zusage die exklusive Endzeit in Unix-Millisekunden. Vor diesem Zeitpunkt muss das Projekt selbst anhalten. Nach warm() setzt resume(ms) nur bei freiem Budget fort. Der Dienst unterbricht keine fremden Prozesse. reserve() ist die Kurzform für 1000 ms. Dasselbe Modell erhält auf beiden Karten zusammen maximal 180 s je gleitenden 600 s. Reservierte Zeit zählt vollständig, auch bei vorzeitigem Ende. Zeitfenster desselben Modells überlappen nicht. Das lokale Zeitbuch wird vor Zusage ergänzt. Die Systemuhr muss korrekt laufen. Inaktive Modelle werden nie selbständig geweckt.

## r9 · Erste Projektanbindung
Das Beispiel papier ruft aus dem DepotSchlopf-Stammordner ausschließlich depot_berater lokale-ki status und lokale-ki sparsam auf. Es setzt einen laufenden eigenen lokalen Ollama auf Port 11435 voraus. Nur verwenden, wenn der Modellprozess bereits nachweislich an genau diese Karte gebunden ist. Die PCI-Angabe steuert Ollama nicht. VRAM-Bedarf und verbleibendes Prozessbudget sind in MiB anzugeben. Das Budget der Konsole wäre hierfür ungeeignet.

    PFAD\papier.exe PFAD\depot_berater.exe MODELL PCI BEDARF SPIELRAUM < papier.txt

Die Belege gehen direkt an den Berater. Keine automatische Wiederholung und kein Handelsaufruf. 100 Sekunden für die Analyse einschließlich Aufbau, deshalb maximal ein solcher voller Block je zehn Minuten. Die Vormerkung bleibt bis zur bestätigten Entladung bestehen. Status und Analyse müssen aus demselben lokalen DepotSchlopf-Bestand kommen. Bei fehlendem Dienst startet das Beispiel keine GPU-Arbeit. Bestehende Projekte bleiben eigenständig lauffähig. Mit einer Testgegenstelle geprüft, keine echte Modelllaufzeit zugesichert.
