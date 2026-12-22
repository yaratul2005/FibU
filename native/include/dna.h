#ifndef FIBU_DNA_H
#define FIBU_DNA_H

/* FibU DNA / RNA base — C layer, combined with the binary/galaxy base.
 * DNA: one 16-bit gene per meaningful word + FNV-1a fingerprint of the
 * normalized text. RNA: genes complemented with XOR 0x5A5A; matching two
 * RNA strands gives the overlap score used for anti-duplication and
 * solar-system assignment. Mirrors src/dna.rs. See docs/DNA_RNA_MODEL.md. */

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define FIBU_NEAR_DUPLICATE_THRESHOLD 0.90
#define FIBU_SYSTEM_MATCH_THRESHOLD   0.50

/* 16-bit gene for one word (case-insensitive). */
uint16_t fibu_gene(const char *word);

/* Extract genes from text into out (words of 3+ alphanumeric chars).
 * Returns the number of genes written. */
size_t fibu_dna_genes(const char *text, uint16_t *out, size_t out_cap);

/* FNV-1a fingerprint of the normalized text (words joined by spaces). */
uint64_t fibu_dna_fingerprint(const char *text);

/* Transcribe DNA genes to the RNA strand (complement each gene). */
void fibu_rna_transcribe(const uint16_t *dna, size_t n, uint16_t *rna_out);

/* RNA match score 0..1 (Jaccard overlap of gene sets). */
double fibu_rna_match(const uint16_t *a, size_t na, const uint16_t *b, size_t nb);

#ifdef __cplusplus
}
#endif

#endif /* FIBU_DNA_H */
