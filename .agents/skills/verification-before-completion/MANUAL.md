# Verification Before Completion — Skill Manual

## Metadata Block
- **Bundle**: `superpowers`
- **Skill Path**: `.agents/skills/superpowers/skills/verification-before-completion`
- **Upstream Source**: `https://github.com/obra/superpowers`

---

## What It Does
The **Verification Before Completion** skill is a universal quality gate and anti-hallucination barrier. It dictates that **no completion claims, expressions of satisfaction, or pull requests may be made without fresh, incontrovertible empirical evidence.**

Agents have an innate propensity to claim "Done!", "Fixed!", or "All tests pass!" based on assumptions, past runs, or visual inspection of diffs without actually running verification commands in the current turn. This skill establishes a strict gate function:
1. **Identify**: Determine the exact command that decisively proves the claim (e.g., test runner, linter, build compiler).
2. **Run**: Execute the full, fresh verification command.
3. **Read**: Examine the complete output, check the process exit code, and count passing/failing assertions.
4. **Verify**: Compare the observed output against the claim.
5. **State**: Only make the claim if and only if verified by output in the current turn.

---

## Where to Use It
Trigger this skill whenever you are about to:
- Claim that any task, bug fix, or feature is complete.
- State that tests are passing, linting is clean, or the build succeeds.
- Commit code, push branches, or open pull requests.
- Express satisfaction ("Great!", "Perfect!", "Everything looks good!").
- Hand off execution back to the user.

---

## Available Commands & Triggers
- **Triggers**:
  - Reaching the end of a task in `superpowers:executing-plans` or `superpowers:subagent-driven-development`.
  - Preparing to declare a bug resolved in `superpowers:systematic-debugging`.
  - Internal check: Fires whenever the agent is tempted to say "Everything is working now."

---

## Example Workflow

### 1. Context
An agent has just refactored `src/auth/jwt.ts` and updated unit tests. It feels confident the code is correct.

### 2. The Verification Gate

#### ❌ Bad / Disallowed Behavior
> "I've updated `src/auth/jwt.ts` with the new expiration logic. Everything looks great and should pass now! Let me commit this."
*(The agent never ran the tests in this message; it inferred success from reading its own diff).*

#### ✅ Disciplined Verification Behavior
1. **Identify Command**: `npm test tests/auth/jwt.test.ts`
2. **Run Command**:
   ```bash
   npm test tests/auth/jwt.test.ts
   ```
3. **Read Output**:
   ```
   PASS tests/auth/jwt.test.ts
     ✓ should issue token with 15m expiration (12ms)
     ✓ should reject expired tokens (8ms)
   Test Suites: 1 passed, 1 total
   Tests:       2 passed, 2 total
   Exit Code:   0
   ```
4. **State Claim with Evidence**:
   > "Ran `npm test tests/auth/jwt.test.ts`. 2 of 2 tests passed with exit code 0. JWT expiration is verified and working. Ready to commit."

---

## Iron Laws, Red Flags & Best Practices

### Hard Gates & Iron Laws
- **THE IRON LAW**: `NO COMPLETION CLAIMS WITHOUT FRESH VERIFICATION EVIDENCE`. If you have not executed the verification command in the current message/turn, you are strictly prohibited from claiming the work passes.
- **Evidence Before Assertions**: Every claim must be accompanied by the exact command executed and the quantitative output (e.g., "34/34 tests passed", "Build exited with 0").
- **Never Trust Subagent Success Claims Blindly**: If a worker subagent reports "I finished the task and tests pass", the parent must inspect the commit diff and re-verify or inspect the test runner output.
- **Linter ≠ Compiler**: A clean linter run does NOT prove the build succeeds. Run the compiler / typechecker / test suite.

### Red Flags & Rationalizations to Avoid
| Rationalization | Reality |
| :--- | :--- |
| *"The change was tiny, it should work now."* | "Should" is not evidence. Run the verification command. |
| *"Tests passed earlier in the session."* | A passing run 10 turns ago does not prove the current tree. Run it fresh. |
| *"I'm confident in my code."* | Confidence is an emotion; evidence is an empirical fact. Prove it. |
| *"I'll just say 'All done!' so the user knows I'm finished."* | Expressing satisfaction before running verification is lying by assumption. Run the command first. |

### Superpowers Skill Chaining
- **Enforced inside**: `superpowers:test-driven-development`, `superpowers:systematic-debugging`, `superpowers:executing-plans`, and `superpowers:subagent-driven-development`.
- **Precedes**: `superpowers:finishing-a-development-branch`.


---

## Copying This Skill to a Target Project

**Bash / Zsh (macOS / Linux):**
```bash
TARGET_PROJECT="/path/to/your-project"
mkdir -p "$TARGET_PROJECT/.agents/skills"
cp -r .agents/skills/superpowers/skills/verification-before-completion "$TARGET_PROJECT/.agents/skills/"
```

**PowerShell (Windows):**
```powershell
$targetProject = "C:\path\to\your-project"
New-Item -ItemType Directory -Force -Path "$targetProject\.agents\skills" | Out-Null
Copy-Item -Path ".agents\skills\superpowers\skills\verification-before-completion" -Destination "$targetProject\.agents\skills\" -Recurse -Force
```
