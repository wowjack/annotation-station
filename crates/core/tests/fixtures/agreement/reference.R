# Runs the agreement fixtures through an independent implementation: the R package `irr`.
# Prints `case,code,statistic,value`; an empty value means undefined.
# Run with `just agreement-reference`, which writes reference.csv beside this file.
suppressPackageStartupMessages(library(irr))

dir <- commandArgs(trailingOnly = TRUE)[1]
out <- function(case, code, statistic, value) {
  shown <- if (is.null(value) || !is.finite(value)) "" else sprintf("%.15g", value)
  cat(case, code, statistic, shown, sep = ",")
  cat("\n")
}
ratings <- function(case) {
  data <- read.csv(file.path(dir, paste0(case, ".csv")), na.strings = "", colClasses = "character")
  as.matrix(data[, -1])
}
varies <- function(x) length(unique(x[!is.na(x)])) > 1

# Percent agreement pooled over all pairs of raters, each on the units both rated.
pooled <- function(x) {
  same <- 0
  total <- 0
  for (p in combn(ncol(x), 2, simplify = FALSE)) {
    both <- na.omit(x[, p])
    if (nrow(both) == 0) next
    same <- same + agree(both)$value / 100 * nrow(both)
    total <- total + nrow(both)
  }
  same / total
}
statistics <- function(case, code, x) {
  out(case, code, "percent_agreement", pooled(x))
  kappas <- c()
  for (p in combn(ncol(x), 2, simplify = FALSE)) {
    both <- na.omit(x[, p])
    k <- if (nrow(both) > 0 && varies(both)) kappa2(both)$value else NA
    out(case, code, paste0("cohen_kappa_", p[1], "_", p[2]), k)
    kappas <- c(kappas, k)
  }
  out(case, code, "cohen_kappa", mean(kappas, na.rm = TRUE))
  full <- na.omit(x)
  out(case, code, "fleiss_kappa", if (nrow(full) > 0 && varies(full)) kappam.fleiss(full)$value else NA)
  # irr wants numbers, one row per rater. When nothing is missing, irr 0.84.1 weights each
  # unit by 1 instead of 1 / (raters - 1), which is wrong for more than two raters. An
  # added unit without ratings makes it take the correct path and changes nothing else.
  levels <- matrix(as.numeric(factor(x)), nrow(x))
  comparable <- rowSums(!is.na(x)) > 1
  out(case, code, "krippendorff_alpha",
      if (varies(x[comparable, ])) kripp.alpha(cbind(t(levels), NA), "nominal")$value else NA)
}

cat("case,code,statistic,value\n")
for (case in c("cohen-2x2", "fleiss-10x14", "fleiss-1971", "krippendorff-binary", "krippendorff-missing")) {
  statistics(case, "", ratings(case))
}

# Codings: each cell is a set of codes; every code is judged present or absent.
sets <- ratings("codings")
for (code in c("Always", "Loops", "Never", "Rare", "Recursion", "Tests")) {
  present <- apply(sets, 2, function(column) {
    ifelse(is.na(column), NA, as.integer(vapply(strsplit(column, ";"), function(s) code %in% s, TRUE)))
  })
  statistics("codings", code, present)
}
out("codings", "", "exact_set", pooled(sets))
