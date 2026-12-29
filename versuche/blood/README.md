# Versuch: Blood in GpuSchlopf

Drei Bausteine von GpuSchlopf in [Blood](https://github.com/anomalyco/blood) 0.0.26, getrennt vom Dienst.
Nichts hier wird vom Rust-Code benutzt.

- `budget.blood`: gleitendes Zeitbudget aus `src/budget.rs` (r21), ohne Zeitbuch auf der Platte
- `nvml.blood`: NVML zur Laufzeit laden und Temperaturen lesen
- `pipe.blood`: benannte Pipe unter Windows
- `vergleich/budget.rs`: dieselbe Last in Rust
- `fake/nvml.c`: erfundene Karten für den Test

```sh
blood test
blood build -o app
```

Blood ist laut Hersteller sehr früh, nicht für den Produktivbetrieb gedacht und vor 1.0 ohne Abwärtskompatibilität.
