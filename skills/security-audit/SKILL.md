---
name: security-audit
description: Concrete security audit and threat-modeling checklist covering auth/authz, injection, SSRF, path traversal, secrets, XSS/CSRF, supply chain, and DoS/resource bounds. Load when auditing code, reviewing PRs, or writing security-sensitive features.
---

# Security Audit & Threat-Modeling Checklist

Trace **untrusted inputs → validation → authorization → sinks → outputs**. Report only real, concrete issues with `path:line`, exploit scenario, and minimal fix.

## 1. Authentication & Authorization
- Is authentication enforced on every non-public route/action?
- Is object-level authorization checked (IDOR: can User A read/modify User B's record by guessing an ID)?
- Are admin/privileged actions gated server-side (never trusting client flags or hidden UI)?
- Are tokens/passwords compared in constant time and hashed with modern KDFs (`argon2id`/`scrypt`/`bcrypt`)?

## 2. Injection & Untrusted Execution
- **Command injection**: Are subprocesses invoked with explicit argv arrays (`execFile`/`Bun.spawn`) and `--` option terminators (zero shell string interpolation)?
- **SQL/NoSQL injection**: Are all queries strictly parameterized?
- **XSS / HTML / Template injection**: Is untrusted text escaped/sanitized? Are `href`/`src` URLs restricted to `http:`/`https:`?
- **Prompt injection (AI/agent apps)**: Is untrusted external text (web pages, PDFs, emails, search snippets) clearly delimited as data and kept out of privileged system prompts?

## 3. Network & Filesystem Boundaries
- **SSRF**: Do user/model-supplied URL fetches block non-HTTP(S) schemes, embedded credentials, private/loopback/link-local/metadata IPv4+IPv6 ranges, DNS rebinding, and cross-origin `Authorization`/`Cookie` redirect leaks?
- **Path traversal**: Do file operations resolve symlinks (`realpath`) and confine strictly inside the allowed root directory (checking `rel === ".." || rel.startsWith(".." + path.sep)`)?
- **Sensitive files**: Are `.env`, private keys, and credentials protected from accidental reads, logs, or commits?

## 4. Resource Exhaustion & Secrets
- **DoS / OOM**: Are network bodies, file reads, decompression streams, subprocess stdout, regexes (ReDoS), and in-memory caches strictly bounded with timeouts and size caps?
- **Secrets hygiene**: Zero hardcoded tokens/keys in source; zero secrets echoed in error messages, logs, or URLs.

## 5. Report Format
Rank findings strictly as **CRITICAL / HIGH / MEDIUM / LOW**. For each finding state:
1. Exact `path:line`
2. Concrete attack / failure path
3. Minimal, verified fix
