---
name: source-verification
description: Audit technical claims, benchmarks, security advisories, API behavior, and conflicting sources. Load before fact-checking to unlock academic_search and focused_fetch on the next step.
---

# Source Verification & Fact-Checking Protocol

Use this checklist whenever you need to verify whether a claim is actually true, current, and accurately represented.

## 1. Extract Atomic Claims
Split the statement to check into testable, atomic claims (one metric, behavior, date, version, or causal claim per item).

## 2. Rank Source Authority (Prefer Higher Tiers)
1. **Tier 1 (Primary)**: Source code, official specification/RFC, official release notes/changelog, peer-reviewed paper with reproducible methodology, official vendor security advisory/CVE record.
2. **Tier 2 (Official Secondary)**: Official project documentation, maintainer GitHub issues/PRs, engineering posts from the authors.
3. **Tier 3 (Independent Secondary)**: Reputable third-party benchmarks with published methodology, independent technical reviews.
4. **Tier 4 (Weak — Never Sole Proof)**: Random blogs, SEO aggregators, undated forum comments, marketing landing pages, AI-generated summaries.

Rule: A Tier 4 source can point you toward a Tier 1/2 source, never prove a technical fact by itself.

## 3. Check 4 Failure Modes
For every critical claim, explicitly verify:
- **Freshness**: When was the source published? Does a newer release/version supersede it?
- **Exact Scope**: Under what hardware, version, quantization, dataset, or configuration did the claim hold?
- **Quote Accuracy**: Open the actual source (`webfetch` or `read` for local files) and verify it says what the citation claims it says.
- **Independence**: Are two articles actually independent, or do both just cite the same original blog/post?

## 4. Assign Verdict Per Claim
Classify each atomic claim strictly as one of:
- **SUPPORTED**: Confirmed by Tier 1/2 evidence (or ≥2 independent Tier 3 sources) matching current scope.
- **PARTIALLY SUPPORTED / CONDITIONAL**: True only under specific versions, flags, or caveats (state them).
- **CONTRADICTED**: Refuted by higher-tier or newer primary evidence (cite both).
- **UNVERIFIED**: No authoritative source found (do not guess).

## 5. Final Audit
Before delivering your verdict, double-check that every cited URL and every local `path:line` reference was directly read and verified in this session.
