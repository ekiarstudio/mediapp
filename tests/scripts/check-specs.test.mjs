import { join } from 'node:path';
import { describe, expect, test } from 'vitest';
import { readSpecs, scan } from '../../scripts/check-specs.mjs';

const root = join(import.meta.dirname, '..', '..');
const fixture = (name) => join(root, 'scripts', 'fixtures', 'specs', name);
const SPEC = 'specs/001-example/spec.md';

function requirement(result, id) {
  return result.requirements.get(id);
}

describe('spec check: reading specs', () => {
  test('s001_r13_missing_status_names_the_file', () => {
    const result = readSpecs(fixture('status-missing'));
    expect(result.problems).toHaveLength(1);
    expect(result.problems[0].file).toBe(SPEC);
    expect(result.problems[0].message).toMatch(/status/i);
  });

  test('s001_r13_unknown_status_names_the_file', () => {
    const result = readSpecs(fixture('status-unknown'));
    expect(result.problems).toHaveLength(1);
    expect(result.problems[0].file).toBe(SPEC);
    expect(result.problems[0].message).toContain('Finished');
    expect(result.problems[0].message).toMatch(/Draft.*Approved.*In progress.*Implemented.*Superseded/);
  });

  test('s001_r13_status_with_bracket_note_is_read', () => {
    const result = readSpecs(fixture('status-note'));
    expect(result.problems).toEqual([]);
    expect(result.specs[0].status).toBe('Approved');
  });

  test('s001_r13_in_progress_status_is_read', () => {
    const result = readSpecs(fixture('status-in-progress'));
    expect(result.problems).toEqual([]);
    expect(result.specs[0].status).toBe('In progress');
  });

  test('s001_r13_crlf_spec_is_read', () => {
    const result = readSpecs(fixture('crlf'));
    expect(result.problems).toEqual([]);
    expect(result.specs[0].status).toBe('Implemented');
    expect([...result.requirements.keys()]).toEqual(['S001-R1', 'S001-R2', 'S001-N1']);
    expect(requirement(result, 'S001-R1').removed).toBe(false);
    expect(requirement(result, 'S001-R2').removed).toBe(true);
  });

  test('s001_r13_requirement_lines_are_read', () => {
    const result = readSpecs(fixture('requirements'));
    expect(result.problems).toEqual([]);
    // Only list lines that start with a bold ID; not prose, not code blocks.
    expect([...result.requirements.keys()]).toEqual(['S001-R1', 'S001-R2', 'S001-R3', 'S001-R4', 'S001-N1', 'S001-R5']);
    const r1 = requirement(result, 'S001-R1');
    expect(r1).toMatchObject({ kind: 'R', file: SPEC, line: 10, status: 'Draft', removed: false });
    expect(requirement(result, 'S001-N1').kind).toBe('N');
    expect(requirement(result, 'S001-R3').removed).toBe(false);
    expect(requirement(result, 'S001-R4').removed).toBe(false);
    expect(requirement(result, 'S001-N1').removed).toBe(false);
  });

  test('s001_r13_removed_marker_on_wrapped_line', () => {
    const result = readSpecs(fixture('requirements'));
    // The marker is split over the second and third line of the item.
    expect(requirement(result, 'S001-R2').removed).toBe(true);
    // The marker is in an indented second paragraph of the item.
    expect(requirement(result, 'S001-R5').removed).toBe(true);
  });

  test('s001_r13_duplicate_id_fails', () => {
    const result = readSpecs(fixture('duplicate'));
    expect(result.problems).toHaveLength(1);
    const [problem] = result.problems;
    expect(problem.file).toBe('specs/002-other/spec.md');
    expect(problem.message).toContain('S001-R2');
    expect(problem.message).toContain('specs/001-example/spec.md');
  });

  test('s001_r13_duplicate_id_in_one_file_fails', () => {
    const result = readSpecs(fixture('duplicate-in-file'));
    expect(result.problems).toHaveLength(1);
    expect(result.problems[0]).toMatchObject({ file: SPEC, line: 11 });
    expect(result.problems[0].message).toContain('S001-R1');
  });

  test('s001_r13_markdown_is_read_as_markdown', () => {
    const result = readSpecs(fixture('markdown'));
    expect(result.problems).toEqual([]);
    // An escaped pipe stays inside the Status cell.
    expect(result.specs[0].status).toBe('Draft');
    // Numbered items count; lines in fenced and indented code blocks do not.
    expect([...result.requirements.keys()]).toEqual([
      'S001-R1',
      'S001-R2',
      'S001-R3',
      'S001-R4',
      'S001-R5',
      'S001-R6',
      'S001-R7',
      'S001-R8',
      'S001-R9',
    ]);
    const removed = [...result.requirements.values()].filter((r) => r.removed).map((r) => r.id);
    // R4: a nested requirement's marker is its own, not its parent's (R3).
    // R5: a paragraph indented with a tab belongs to the item.
    // R6, R7: a sibling item and a paragraph after a thematic break do not.
    // R8: a marker inside a code block in the item is an example.
    expect(removed).toEqual(['S001-R4', 'S001-R5']);
  });

  test('s001_r13_unclosed_code_block_fails', () => {
    const result = readSpecs(fixture('unclosed-fence'));
    expect(result.problems).toHaveLength(1);
    expect(result.problems[0]).toMatchObject({ file: SPEC, line: 12 });
    expect(result.problems[0].message).toMatch(/never closed/);
    expect([...result.requirements.keys()]).toEqual(['S001-R1']);
  });

  test('s001_r13_second_status_row_fails', () => {
    const result = readSpecs(fixture('status-twice'));
    expect(result.problems).toHaveLength(1);
    expect(result.problems[0]).toMatchObject({ file: SPEC, line: 6 });
    expect(result.specs[0].status).toBe('Draft');
  });

  test('s001_r13_status_row_without_leading_pipe_is_read', () => {
    const result = readSpecs(fixture('status-no-leading-pipe'));
    expect(result.problems).toEqual([]);
    expect(result.specs[0].status).toBe('Approved');
  });

  test('s001_r13_spec_file_name_must_be_lower_case', () => {
    const result = readSpecs(fixture('spec-name-case'));
    expect(result.specs).toEqual([]);
    expect(result.problems).toHaveLength(1);
    expect(result.problems[0].file).toBe('specs/001-example/Spec.md');
    expect(result.problems[0].message).toContain('spec.md');
  });

  test('s001_r13_real_specs_folder_reads_cleanly', () => {
    const result = readSpecs(root);
    expect(result.problems).toEqual([]);
    const files = result.specs.map((spec) => spec.file);
    expect(files).toContain('specs/000-product/spec.md');
    expect(files).toContain('specs/001-app-skeleton/spec.md');
    // Fixtures and templates are never read as real specs.
    expect(files.every((file) => /^specs\/\d{3}-[^/]+\/spec\.md$/.test(file))).toBe(true);
    expect(requirement(result, 'S001-R19')).toBeDefined();
    expect(requirement(result, 'S000-N5')).toBeDefined();
  });
});

describe('spec check: tests against requirements', () => {
  const result = scan(fixture('coverage'));
  const uncovered = result.problems.filter((p) => p.rule === 'R11').map((p) => p.id);
  const badNames = result.problems.filter((p) => p.rule === 'R12').map((p) => p.test);
  const testsNaming = (id) => result.tests.filter((t) => t.id === id);

  test('s001_r11_exact_problem_list', () => {
    expect(uncovered.sort()).toEqual(
      [
        'S001-R2',
        'S001-R3',
        'S001-R4',
        'S001-R5',
        'S001-R6',
        'S001-R8',
        'S001-R9',
        'S001-R11',
        'S001-R15',
        'S001-R17',
        'S001-R18',
        'S001-R21',
        'S001-R22',
        'S001-R26',
        'S001-R27',
        'S001-R28',
        'S001-R30',
        'S001-R31',
        'S001-R32',
        'S001-R33',
        'S001-R34',
        'S001-R37',
        'S001-R38',
        'S001-R39',
        'S001-R43',
      ].sort(),
    );
    expect(badNames.sort()).toEqual(
      [
        's001_r13_names_a_removed_requirement',
        's001_r99_unknown_requirement',
        's009_r1_unknown_spec',
        's001_r98_skipped_but_unknown',
        's003_r2_names_a_removed_requirement',
        's001_r92_after_template',
      ].sort(),
    );
    expect(result.problems).toHaveLength(uncovered.length + badNames.length);
  });

  test('s001_r11_missing_test_names_the_requirement', () => {
    const problem = result.problems.find((p) => p.id === 'S001-R2');
    expect(problem).toMatchObject({ rule: 'R11', file: 'specs/001-done/spec.md', line: 10 });
    expect(problem.message).toContain('S001-R2');
  });

  test('s001_r11_covered_requirement_passes', () => {
    for (const id of ['S001-R1', 'S001-R7', 'S001-R10', 'S001-R14', 'S001-R16', 'S001-R19', 'S001-R20', 'S001-R23']) {
      expect(uncovered, id).not.toContain(id);
      expect(
        testsNaming(id).some((t) => t.counted),
        id,
      ).toBe(true);
    }
  });

  test('s001_r11_skip_todo_skipif_runif_are_not_counted', () => {
    for (const id of ['S001-R2', 'S001-R3', 'S001-R4', 'S001-R5', 'S001-R6']) {
      const found = testsNaming(id);
      expect(found, id).toHaveLength(1);
      expect(found[0].counted, id).toBe(false);
    }
  });

  test('s001_r11_runtime_skip_is_counted', () => {
    expect(testsNaming('S001-R7')[0].counted).toBe(true);
    expect(testsNaming('S001-R19')[0].counted).toBe(true);
  });

  test('s001_r11_comment_only_is_not_counted', () => {
    expect(testsNaming('S001-R8')).toEqual([]);
    expect(uncovered).toContain('S001-R8');
  });

  test('s001_r11_commented_out_test_is_not_counted', () => {
    expect(testsNaming('S001-R9')).toEqual([]);
    // Rust names in comments, strings and raw strings are not tests either.
    expect(testsNaming('S001-R17')).toEqual([]);
    // Nor are names inside strings, regular expressions and templates.
    for (const id of ['S001-R93', 'S001-R94', 'S001-R95', 'S001-R97']) {
      expect(testsNaming(id), id).toEqual([]);
    }
  });

  test('s001_r11_r1_does_not_cover_r11', () => {
    expect(testsNaming('S001-R1').map((t) => t.name)).toEqual(['s001_r1_covered', 's001_r1_not_r11']);
    expect(testsNaming('S001-R11')).toEqual([]);
    expect(uncovered).toContain('S001-R11');
  });

  test('s001_r11_two_tests_for_one_requirement', () => {
    const found = testsNaming('S001-R10');
    expect(found.map((t) => t.file).sort()).toEqual(['tests/app.test.ts', 'tests/other.test.mjs']);
    expect(uncovered).not.toContain('S001-R10');
  });

  test('s001_r11_untested_n_requirement_passes', () => {
    expect(result.problems.filter((p) => p.id === 'S001-N1')).toEqual([]);
  });

  test('s001_r12_test_naming_an_n_id_passes', () => {
    expect(testsNaming('S001-N2')).toHaveLength(2);
    expect(badNames.filter((name) => name.startsWith('s001_n2'))).toEqual([]);
  });

  test('s001_r11_removed_requirement_unnamed_passes', () => {
    expect(result.problems.filter((p) => p.id === 'S001-R12')).toEqual([]);
  });

  test('s001_r12_removed_requirement_named_fails', () => {
    const problem = result.problems.find((p) => p.test === 's001_r13_names_a_removed_requirement');
    expect(problem).toMatchObject({ rule: 'R12', id: 'S001-R13', file: 'tests/app.test.ts' });
    expect(problem.message).toMatch(/removed/);
    expect(problem.message).toContain('s001_r13_names_a_removed_requirement');
  });

  test('s001_r12_unknown_id_fails', () => {
    const problem = result.problems.find((p) => p.test === 's001_r99_unknown_requirement');
    expect(problem).toMatchObject({ rule: 'R12', id: 'S001-R99', file: 'tests/app.test.ts' });
    expect(problem.message).toContain('s001_r99_unknown_requirement');
    expect(problem.message).toMatch(/no spec defines/);
    // A skipped test still names the ID, so a bad name fails even when skipped.
    expect(badNames).toContain('s001_r98_skipped_but_unknown');
    expect(badNames).toContain('s009_r1_unknown_spec');
  });

  test('s001_r11_draft_spec_needs_no_tests', () => {
    expect(result.problems.filter((p) => p.id?.startsWith('S002-'))).toEqual([]);
  });

  test('s001_r12_superseded_ids_stay_valid_unless_removed', () => {
    expect(uncovered.filter((id) => id.startsWith('S003-'))).toEqual([]);
    expect(badNames).not.toContain('s003_r1_still_named_after_superseded');
    expect(badNames).toContain('s003_r2_names_a_removed_requirement');
  });

  test('s001_r11_rust_tests_and_stacked_attributes', () => {
    const r14 = testsNaming('S001-R14');
    expect(r14).toMatchObject([{ kind: 'rust', file: 'src-tauri/src/lib.rs', line: 12, counted: true }]);
    expect(testsNaming('S001-R16')).toMatchObject([{ file: 'crates/core/src/lib.rs', counted: true }]);
    expect(testsNaming('S001-R23')[0].counted).toBe(true);
    // #[ignore], a cfg on the test, or a cfg on its module: not always run.
    for (const id of ['S001-R15', 'S001-R18', 'S001-R22']) {
      const found = testsNaming(id);
      expect(found, id).toHaveLength(1);
      expect(found[0].counted, id).toBe(false);
    }
  });

  test('s001_r11_only_test_files_are_scanned', () => {
    expect(testsNaming('S001-R21')).toEqual([]);
    expect(testsNaming('S001-R96')).toEqual([]);
    expect(result.tests.every((t) => !t.file.startsWith('scripts/fixtures/'))).toBe(true);
  });

  test('s001_r11_crlf_and_bom_test_file_is_read', () => {
    expect(testsNaming('S001-R24')).toMatchObject([{ file: 'tests/crlf/bom.test.ts', line: 4, counted: true }]);
  });

  test('s001_r12_regex_in_template_hides_nothing', () => {
    expect(testsNaming('S001-R25')[0].counted).toBe(true);
    expect(badNames).toContain('s001_r92_after_template');
  });

  test('s001_r11_options_object_skip_is_not_counted', () => {
    for (const id of ['S001-R26', 'S001-R27', 'S001-R28']) {
      expect(testsNaming(id)[0].counted, id).toBe(false);
    }
    expect(testsNaming('S001-R29')[0].counted).toBe(true);
  });

  test('s001_r11_title_built_from_pieces_names_nothing', () => {
    const pieces = result.tests.filter(
      (t) => t.file === 'tests/tricky.test.ts' && t.name.startsWith('s001_r3') && !t.id,
    );
    expect(pieces).toHaveLength(1);
    expect(testsNaming('S001-R3').filter((t) => t.file === 'tests/tricky.test.ts')).toEqual([]);
    expect(uncovered).toContain('S001-R30');
  });

  test('s001_r11_postfix_increment_is_not_a_regex', () => {
    expect(testsNaming('S001-R31')).toMatchObject([{ counted: false }]);
  });

  test('s001_r11_private_method_is_not_a_test', () => {
    expect(testsNaming('S001-R32')).toEqual([]);
  });

  test('s001_r11_expected_failure_is_not_counted', () => {
    const found = testsNaming('S001-R33');
    expect(found).toHaveLength(2);
    expect(found.every((t) => !t.counted)).toBe(true);
  });

  test('s001_r11_conditional_declaration_is_not_counted', () => {
    const found = testsNaming('S001-R34');
    expect(found).toHaveLength(5);
    expect(found.every((t) => !t.counted)).toBe(true);
    expect(testsNaming('S001-R35')[0].counted).toBe(true);
  });

  test('s001_r11_escaped_title_is_decoded', () => {
    expect(testsNaming('S001-R36')).toMatchObject([{ name: 's001_r36_escaped', counted: true }]);
  });

  test('s001_r11_rust_conditional_module_files_are_not_counted', () => {
    expect(testsNaming('S001-R37').map((t) => [t.file, t.counted])).toEqual([
      ['src-tauri/src/mac/deep.rs', false],
      ['src-tauri/src/mac.rs', false],
    ]);
    expect(testsNaming('S001-R38')).toMatchObject([{ file: 'src-tauri/src/elsewhere/other.rs', counted: false }]);
  });

  test('s001_r11_rust_tests_outside_module_level_are_not_counted', () => {
    const found = testsNaming('S001-R39');
    expect(found).toHaveLength(3);
    expect(found.every((t) => !t.counted)).toBe(true);
  });

  test('s001_r11_rust_literals_and_cfg_variants', () => {
    expect(testsNaming('S001-R40')[0].counted).toBe(true);
    expect(testsNaming('S001-R41')).toMatchObject([{ name: 's001_r41_raw_identifier', counted: true }]);
    expect(testsNaming('S001-R42')[0].counted).toBe(true);
    expect(testsNaming('S001-R43')[0].counted).toBe(false);
  });

  test('s001_r11_fixtures_folders_are_not_scanned', () => {
    expect(testsNaming('S001-R91')).toEqual([]);
  });

  test('s001_r12_real_repository_passes', () => {
    const real = scan(root);
    expect(real.problems).toEqual([]);
    expect(real.tests.some((t) => t.name === 's001_r19_contributing_note_states_policy')).toBe(true);
    expect(real.tests.every((t) => !t.file.startsWith('scripts/fixtures/'))).toBe(true);
  });
});

// T20: the check run on this repository, with S001 treated as Implemented,
// finds nothing: every functional requirement of S001 has a counted test.
test('s001_r11_this_spec_is_covered', () => {
  const result = scan(root, { implemented: ['S001'] });
  expect(result.problems).toEqual([]);
  // IDs are never reused, so S001's functional requirements, removed ones
  // included, stay R1 to R19 unless the owners add one. Pinning the list
  // catches a reader that silently drops a requirement.
  const { requirements } = readSpecs(root);
  const all = [...requirements.values()].filter((requirement) => requirement.id.startsWith('S001-R'));
  expect(all.map((requirement) => requirement.id)).toEqual(
    Array.from({ length: 19 }, (_, index) => `S001-R${index + 1}`),
  );
  const required = all.filter((requirement) => !requirement.removed);
  const counted = new Set(result.tests.filter((found) => found.counted).map((found) => found.id));
  for (const requirement of required) expect(counted.has(requirement.id), requirement.id).toBe(true);
});
