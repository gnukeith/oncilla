---
name: paper-synthesis
description: Find, read, critique, and compare academic papers, preprints, RFCs, and research PDFs. Load before paper analysis to unlock academic_search and focused_fetch on the next step.
---

# Academic Paper & Technical Spec Synthesis

Follow this disciplined reading order instead of skimming linearly from page 1 to the end.

## 1. Locate Primary Artifacts
- Search `academic_search(source="arxiv", query=...)` for AI/CS preprints and `academic_search(source="crossref", query=...)` for published DOIs/venues.
- Check `academic_search(source="github", query=...)` for official implementations, weights, or reproduction repos.
- Open paper pages or remote PDFs directly via `focused_fetch(url=..., focusQuery=...)` (works on HTML pages AND remote arXiv PDFs!).

## 2. Three-Pass Bounded Reading (Context-Safe)
Never ingest a 40-page paper blindly into a small context window. Read in 3 targeted passes:
1. **Pass 1 — Triage (Abstract, Intro, Conclusion)**:
   - Fetch the `/abs/` page or first pages (`focused_fetch(url=..., maxChars=6000)`) to get title, authors, date, problem statement, and core claim.
2. **Pass 2 — Method & Experiments (Query-Targeted)**:
   - Call `focused_fetch(url=..., focusQuery="architecture method algorithm")` for the core mechanism.
   - Call `focused_fetch(url=..., focusQuery="benchmark table baseline evaluation ablation")` for quantitative results.
3. **Pass 3 — Limitations & Caveats**:
   - Call `focused_fetch(url=..., focusQuery="limitation failure compute memory cost")` to find hidden constraints, compute budgets, or weak baselines.

## 3. Record Exact Evidence
For every benchmark number or methodological claim:
- Cite the exact URL + section/page/table number and publication date.
- Note exact model sizes, datasets, metrics, quantization/hardware settings, and whether baselines were reproduced or copied from prior papers.

## 4. Required Output Structure
When summarizing or comparing papers, always cover:
1. **Core Problem & Hypothesis** (1–3 sentences)
2. **Method / Key Mechanism** (concrete steps, no buzzwords)
3. **Empirical Results & Baselines** (exact numbers + conditions + page/table citation)
4. **Limitations, Assumptions & Reproducibility** (code available? hardware cost? failure cases?)
5. **Comparison Matrix** (if comparing ≥2 papers: Method | Benchmarks | Compute/Memory | Key Trade-off | Code/Date)
6. **Practical Takeaway**: What actually transfers to real-world local AI / engineering workloads.
