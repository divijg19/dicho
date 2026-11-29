# Curated content

The canonical entry collection served by the Rust application.

`entries.jsonl` contains 52 entries: 40 traditional refranes and sayings, plus expressions, useful sentences, graded material, and literary quotations and excerpts from Cervantes, Góngora, Calderón, Sor Juana, and Bécquer. Every entry has a stable identifier, an English translation marked as draft, a source statement, a licence statement, tags, a difficulty estimate, and one or more vocabulary items.

Difficulty is an optional number from 0.0 to 1.0. It is a heuristic estimate based on sentence length, vocabulary count, and apparent idiomatic content. It is not a CEFR classification and should not be presented as one.

The refran entries were checked against Sbarbi y Osuna's 1922 dictionary. The literary entries come from Cervantes' *Don Quijote*, 1605. The remaining entries are original learning material written for `dicho`. All translations are drafts. Do not promote a translation to reviewed status until it has been checked by a person.

The Rust application embeds this file at build time and does not require Python.
