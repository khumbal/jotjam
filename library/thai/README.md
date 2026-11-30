# Thai word data

What the Rust kb needs to cut Thai into words and to pair a Thai loanword with its English spelling. These files
are data from other projects, under their own licences, not under this repository's MIT licence.

| file | what | from | licence |
|---|---|---|---|
| `words_th.txt` | about 62,000 Thai words, one a line | PyThaiNLP (`pythainlp/corpus/words_th.txt`, v5.4.0) | CC0-1.0 |
| `stopwords_th.txt` | Thai stop words | PyThaiNLP (`pythainlp/corpus/stopwords_th.txt`, v5.4.0) | CC0-1.0 |
| `th_en_transliteration.tsv` | Thai–English transliteration dictionary v1.4, unchanged | Wannaphong Phatthiyaphaibun (2022), `wannaphong/thai-english-transliteration-dictionary`, Zenodo, https://doi.org/10.5281/zenodo.6716672 | CC-BY-4.0 (https://creativecommons.org/licenses/by/4.0/) |

The words are cut with nlpO3 (`nlpo3` on crates.io, Apache-2.0), PyThaiNLP's own maximal-matching cutter in Rust.
