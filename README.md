<h1 align="center">Reference Coverage Probe</h1>

<p align="center">Founder: D. R. Dison (https://www.linkedin.com/in/d-r-dison)</p>

<p align="center">
  <img src="https://img.shields.io/badge/license-Apache--2.0-blue?style=for-the-badge" alt="license Apache--2.0">
  <img src="https://img.shields.io/badge/language-Rust-orange?style=for-the-badge" alt="language Rust">
  <img src="https://img.shields.io/badge/version-0.1.0-blue?style=for-the-badge" alt="version 0.1.0">
</p>

<p align="center"><strong>Checks whether the reference answers of an evaluation set are wide enough to be trusted.</strong></p>

---

## The problem

BLEU and ROUGE rate generated text by how much its words overlap with reference answers that people wrote. When the references are few or all worded alike, a correct answer worded differently scores low, and nothing warns the team.

`reference_coverage_probe` reports:

- how many distinct references each input has, and names empty and repeated ones;
- how different the references of each input are (mean pairwise lexical diversity);
- what share of **known-good paraphrases** (other wordings that a person agrees are correct) score below your threshold, and which ones.

It is a gate for a build job. It does not replace human evaluation, choose a metric, generate paraphrases, or call any model or service.

## Status: version 0.1.0 is built

`cargo test` runs 26 tests and all pass. With `--all-features` and the storage emulators running (`EMULATOR_TESTS=1`), 32 tests run and all pass. Everything was run on one Linux machine only. macOS and Windows are untested, and **no real cloud was ever contacted**.

## Build and use

```
cargo build --release
cargo test

cd conformance/inputs
../../target/release/reference_coverage_probe count --references narrow_references.json --format text
../../target/release/reference_coverage_probe check --references wide_references.json --paraphrases good_paraphrases.json --policy strict_policy.json --format text
```

Commands:

```
reference_coverage_probe check  --references refs.json [--paraphrases good.json] --policy policy.json [--out FILE] [--format json|text]
reference_coverage_probe count  --references refs.json [--out FILE] [--format json|text]
reference_coverage_probe report --input coverage.json [--out FILE] [--format text|json]
```

Exit codes: `0` success, `1` a finding or failed gate, `2` configuration or schema error, `3` unreadable input or location, `4` internal error.

## Input files

```json
{"inputs": [{"id": "capital", "references": ["Paris is the capital of France", "The French capital city is Paris"]}]}
```

The paraphrases file has the same shape with `paraphrases` in place of `references`. A file ending in `.jsonl` holds one input object per line.

```json
{"metric": "rouge_l", "score_threshold": 0.5, "minimum_references": 2,
 "diversity_minimum": 0.2, "diversity_maximum": 0.95,
 "maximum_failing_paraphrase_share": 0.25}
```

| Policy member | Meaning |
|---|---|
| `metric` | `rouge_1`, `rouge_l`, or `bleu` (required) |
| `score_threshold` | a paraphrase fails when its score is below this (required) |
| `minimum_references` | distinct references needed per input (required) |
| `diversity_minimum`, `diversity_maximum` | allowed range, default 0 to 1 |
| `minimum_tokens_for_diversity` | shorter references are left out of diversity, default 3 |
| `maximum_failing_paraphrase_share` | when set, `--paraphrases` is required |
| `tokenizer` | `words` (default) or `characters` for languages written without spaces |

Paraphrases that only copy a reference, or repeat each other, are not tested, so they cannot make a gate pass.

The metrics are this tool's own versioned implementations. **Their scores may differ from other libraries.** The formulas are in the [Specification](docs/2_Specification_v2.txt).

Limits: 20,000,000 bytes per file, 100,000 inputs, 200 texts per input, 2,000 tokens per text, and 2,000,000,000 token comparisons of scoring work.

## Cloud storage (optional, emulator tested only)

The default build reads and writes local files only. Three Cargo features add cloud addresses through the open source `object_store` crate.

| Feature | Address form | Status |
|---|---|---|
| `google_cloud` | `gs://bucket/path` | reading tested against the emulator fake-gcs-server; **writing to real Google is untested**, and that emulator refuses the upload |
| `amazon_web_services` | `s3://bucket/path` | read and write tested against the emulator moto |
| `microsoft_azure` | `abfss://container/path` or `abfss://container@account.dfs.core.windows.net/path` | read and write tested against the emulator Azurite, blob endpoint only |

Each platform uses its standard credential search. `STORAGE_EMULATOR_HOST` is for local test emulators only: when it is set, no real Google credential is used and plain http is allowed, so never set it in production.

## Documents

| Document | What it holds |
|---|---|
| [Definition](docs/1_Definition_v1.txt) | what it is, what it is not, and the prior-art record |
| [Specification](docs/2_Specification_v2.txt) | the requirements |
| [Pseudocode](docs/3_Pseudocode_v2.txt) | the algorithms in English Readable Code |
| [Architecture](docs/4_Architecture_v1.txt) | the Rust design |
| [Refinement](docs/5_Refinement_v2.txt) | test plan, faults found, gate |
| [Completion](docs/6_Completion_v2.txt) | the honest status report |
| [Demonstration](docs/7_Demonstration_v2.txt) | how to show it |
| [Announcing paper](paper/reference_coverage_probe_paper_v1.txt) | the paper for version 0.1.0 |

JSON schemas are in `schemas/` and byte-exact conformance cases in `conformance/`. The rules this repository follows are in [CONSTITUTION.md](CONSTITUTION.md).

## License

Apache-2.0. See [LICENSE](LICENSE).

---

<p align="center">Part of the <strong>AIU</strong> (Artificial Intelligence University) family of open standards and tools.</p>
