# Spec 001 · Done

| | |
|---|---|
| **Status** | Implemented (2026-12-13) |

## Requirements

- **S001-R1** Covered by a test.
- **S001-R2** Only a skipped test.
- **S001-R3** Only a test behind skipIf.
- **S001-R4** Only a todo test.
- **S001-R5** Only a test behind runIf.
- **S001-R6** Only a test inside a skipped describe.
- **S001-R7** A test that skips itself at run time.
- **S001-R8** Named only in a comment.
- **S001-R9** Only a commented-out test.
- **S001-R10** Two tests.
- **S001-R11** Only a test named s001_r1_..., which is not this one.
- **S001-R12** Removed and not named (removed 2026-12-13).
- **S001-R13** Removed but still named by a test (removed
  2026-12-13).
- **S001-R14** A Rust test with stacked attributes.
- **S001-R15** Only an ignored Rust test.
- **S001-R16** A Rust test under crates/.
- **S001-R17** A Rust test name only in a comment or a string.
- **S001-R18** Only a Rust test compiled on one system.
- **S001-R19** A Rust test that returns early on other systems.
- **S001-R20** A table test (test.each).
- **S001-R21** Only a test in a file that is not a test file.
- **S001-R22** Only a Rust test in a module compiled on one system.
- **S001-R23** A Rust test in the usual cfg(test) module.
- **S001-N1** Not tested, which is allowed.
- **S001-N2** Named by a test, which is allowed.
- **S001-R24** A test in a file with CRLF line endings and a BOM.
- **S001-R25** A test after regular expressions inside template expressions.
- **S001-R26** Only a test skipped through its options object.
- **S001-R27** Only a test marked todo through its options object.
- **S001-R28** Only a test inside a describe skipped through its options.
- **S001-R29** A test whose options do not skip it.
- **S001-R30** Only titles built from pieces (concatenation or a template).
- **S001-R31** Only a test in a skipped describe after a postfix increment.
- **S001-R32** Only a call to a private method named #test.
- **S001-R33** Only tests expected to fail (test.fails, fails option).
- **S001-R34** Only tests declared conditionally (if, for, &&, ternary).
- **S001-R35** A test in nested describe callbacks.
- **S001-R36** A test whose title uses an escape sequence.
- **S001-R37** Only Rust tests in an out-of-line module compiled on one system.
- **S001-R38** Only a Rust test in a conditional module with a path attribute.
- **S001-R39** Only Rust tests inside a macro, a fn body or an impl block.
- **S001-R40** A Rust test after a raw C string.
- **S001-R41** A Rust test whose name is a raw identifier.
- **S001-R42** A Rust test in a module under cfg(any(test, doc)).
- **S001-R43** Only a Rust test ignored on one system (cfg_attr).
