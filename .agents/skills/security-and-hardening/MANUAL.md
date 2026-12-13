# Security And Hardening — Skill Manual

| Attribute | Details |
| :--- | :--- |
| **Skill Name** | `security-and-hardening` |
| **Bundle** | `addyosmani-agent-skills` |
| **Skill Path** | `.agents/skills/addyosmani-agent-skills/skills/security-and-hardening/` |
| **Upstream Link** | [https://github.com/addyosmani/agent-skills](https://github.com/addyosmani/agent-skills) |
| **License** | MIT |

---

## What It Does

Hardens code against vulnerabilities. Use when auditing an input handler for vulnerabilities, when handling user input, authentication, data storage, or external integrations, or when checking a login flow is safe against the OWASP Top Ten. Use when building any feature that accepts untrusted data, manages user sessions or session cookies, or interacts with third-party services. Use when auditing dependencies for known vulnerabilities, triaging package-manager audit findings, or assessing supply-chain risk in a new package. Use when personal data or privacy compliance (GDPR, CCPA) is involved.

### Key Capabilities
- **Threat modeling first**: Maps trust boundaries (HTTP requests, uploads, webhooks, third-party APIs, LLM output, and local process/environment values), identifies high-value assets, applies STRIDE per boundary, and writes abuse cases as tests.
- **Three-tier security boundary**: Enforces mandatory *Always Do* rules, gates *Ask First* changes behind human approval, and blocks *Never Do* anti-patterns.
- **Core web & API hardening**: Covers parameterized queries (injection), framework auto-escaping and allowlist sanitization (XSS), resource-ownership authorization checks (IDOR/A01), strong password hashing (`bcrypt` ≥12 rounds, `scrypt`, `argon2`), hardened `httpOnly`/`secure`/`sameSite` cookies, Helmet/CSP headers, explicit CORS allowlists, and shared-store rate limiting.
- **Boundary, SSRF, and destructive-path safety**: Validates inputs via strict schemas (`422` on rejection), restricts uploads by MIME type, size, and magic bytes, prevents SSRF with DNS/private-IP/redirect controls, and protects delete/move/overwrite paths via symlink resolution, allowlisted roots, depth ≥1, and ownership checks.
- **Supply-chain & dependency audits**: Establishes single-lockfile installation boundaries, blocks unreviewed install scripts, triages native lockfile audits by reachability without blind forced upgrades, and reviews package provenance and signatures.
- **Privacy & AI/LLM hardening**: Enforces PII classification, purpose limitation, retention TTLs, end-to-end deletion/export paths (GDPR/CCPA), and OWASP LLM Top 10 defenses (treating model output as untrusted, separating prompts from permissions, partitioning RAG per tenant).

---

## Where to Use It

- Building or auditing API routes, form handlers, file uploads, webhooks, or callbacks that accept untrusted data.
- Implementing or reviewing authentication, password hashing, session cookies, CORS, security headers, or authorization checks.
- Adding server-side URL fetchers (image proxies, link previews, import-from-URL) or destructive filesystem operations on derived paths.
- Auditing dependencies for known advisories, triaging `npm audit` / `pip-audit` / `cargo audit` findings, or evaluating new packages and install scripts.
- Designing schemas, retention policies, and deletion/export workflows for PII/payment data (GDPR, CCPA), or securing AI chatbots, tool-calling agents, and RAG pipelines.

---

## Bundled Files & Prerequisites

### Included Assets
- `references/hardening-patterns.md`
- `references/security-checklist.md`

### Runtime Prerequisites
- None — pure Markdown instructions (no extra packages or binaries required).

---

## Available Commands & Triggers

### Natural-Language Triggers
- *"Audit this input handler and login flow against the OWASP Top Ten."*
- *"Check this file upload, webhook, or URL-fetch endpoint for XSS, IDOR, SSRF, or path traversal."*
- *"Triage these lockfile audit findings and review our dependency supply-chain policy."*
- *"Review how we classify, store, and delete personal data for GDPR/CCPA compliance."*
- *"Harden our LLM feature against prompt injection and untrusted model output."*

### Slash Commands / Directives
- `/security-and-hardening` (or invoke naturally via the triggers above)

---

## Example Workflow

1. **Threat model the feature**: Map every trust boundary (including LLM outputs and process-supplied paths), name the assets at risk, run STRIDE across each boundary, and write the first test from an abuse case.
2. **Apply boundary controls**: Validate incoming payloads with a strict schema, parameterize all database queries, enforce per-resource authorization, and pull concrete implementations from `references/hardening-patterns.md`.
3. **Audit dependencies & privacy**: Verify lockfile boundaries, block unapproved install scripts, run the native package-manager audit, and ensure any PII fields have a stated purpose, TTL, and end-to-end deletion path.
4. **Verify against the checklist**: Walk `references/security-checklist.md` to confirm security headers, generic error responses, shared-store rate limiting on auth endpoints, and zero committed secrets.

---

## Best Practices & Guardrails

- **Never commit or log secrets**: Load secrets from environment variables, keep placeholders in `.env.example`, grep staged diffs before committing, and rotate immediately if a secret hits a remote.
- **Treat all external and LLM output as untrusted**: Never pass user input or model output into `eval()`, `innerHTML`, raw SQL, shells, or unvalidated file paths.
- **Require human approval for high-risk surfaces**: Ask first before altering auth flows, storing new PII/payment categories, adding external integrations, changing CORS, adding uploads, adjusting rate limits, or granting elevated roles.
- **No blind `audit fix --force` or blanket script approvals**: Triage findings by reachability and review upgrades, changelogs, and install scripts explicitly.
- **Enforce containment on destructive path ops**: Resolve symlinks before checking allowlisted roots, depth, and ownership; on refusal, log and stop without falling back to a broader default path.

---

## Copying This Skill to a Target Project

This skill folder is self-contained (including this `MANUAL.md` and any referenced guides/scripts). Copy it one level deep into your project's `.agents/skills/` directory:

**Bash / Zsh (macOS / Linux):**
```bash
TARGET_PROJECT="/path/to/your-project"
mkdir -p "$TARGET_PROJECT/.agents/skills"
cp -r .agents/skills/addyosmani-agent-skills/skills/security-and-hardening "$TARGET_PROJECT/.agents/skills/"
```

**PowerShell (Windows):**
```powershell
$targetProject = "C:\path\to\your-project"
New-Item -ItemType Directory -Force -Path "$targetProject\.agents\skills" | Out-Null
Copy-Item -Path ".agents\skills\addyosmani-agent-skills\skills\security-and-hardening" -Destination "$targetProject\.agents\skills\" -Recurse -Force
```
