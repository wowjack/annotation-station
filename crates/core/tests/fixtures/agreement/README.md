# Agreement fixtures

Each `<case>.csv` has one row per unit and one column per rater; an empty cell is a
missing rating. `reference.csv` holds what the R package `irr` (an independent
implementation) computes from them, written by `reference.R`; an empty value means
undefined. `just agreement-reference` regenerates it with the `irr` pinned through
`flake.nix` (0.84.1). `tests/agreement.rs` checks the core against both the published
values below and `reference.csv`.

| Case | Source | Published value |
|---|---|---|
| `cohen-2x2` | Worked example in Wikipedia, "Cohen's kappa" (20, 5, 10, 15) | Cohen's κ 0.4 |
| `fleiss-10x14` | Worked example in Wikipedia, "Fleiss's kappa": 10 subjects, 14 raters, 5 categories. The article names no source for the data. | Fleiss' κ 0.210 |
| `fleiss-1971` | J. L. Fleiss (1971), "Measuring nominal scale agreement among many raters", Psychological Bulletin 76(5), 378–382: 30 patients, 6 raters, 5 diagnoses. Data as distributed with `irr` (`diagnoses`). | Fleiss' κ 0.430 |
| `krippendorff-binary` | K. Krippendorff (2011), "Computing Krippendorff's Alpha-Reliability", binary data, 2 observers, 10 units | α 0.095 |
| `krippendorff-missing` | The same, nominal data, 4 observers, 12 units, missing values | α 0.743 |
| `codings` | Made up (seeded random), shaped like a project: 4 coders, 60 units, sets of codes, units some did not code, a rare code, and a code everybody always used | — |

`reference.R` also analyzes a code `Never` that nobody used. Where every rating is the
same, `irr` gives no number or fails; `reference.R` writes those cases as undefined
itself, so for them `reference.csv` is not independent evidence.

**A bug in `irr` 0.84.1.** For complete data with more than two raters, `kripp.alpha` does
not divide by the number of raters − 1 and gives a slightly wrong α (0.2104 instead of
0.2156 for `fleiss-10x14`). `reference.R` avoids it by adding a unit without ratings. The
corrected values were confirmed with a second package, `irrCAC` 1.0 (to its 5 decimals),
and `tests/agreement.rs` checks the identity α = κ + (1 − κ) / (units × raters), which
holds between α and Fleiss' κ for complete data.
