# Tasks: add `way typescript` guide topic

## 1. Guide module
- [x] 1.1 Add `src/commands/way/guide/typescript.rs` with the facilitation
      guide raw string (recommended + three typed rules, strict tsconfig
      flags, bracket access, underscore prefix, `declare var`, honest
      widening, staged adoption) and a `guide_typescript(repo_root)`
      detection fn substituting `{typescript_status}`.
- [x] 1.2 Register in `guide/mod.rs` (`mod typescript;` + re-export).

## 2. Command wiring
- [x] 2.1 Add `"typescript"` to `AVAILABLE_TOPICS` in `way/mod.rs`.
- [x] 2.2 Add the `print_topic_guide` match arm + import.

## 3. Docs
- [x] 3.1 One line under the `wai way` section in `docs/src/commands.md`.

## 4. Tests
- [x] 4.1 Topic-listing test: unknown topic error lists `typescript`.
- [x] 4.2 Render test: `wai way typescript` prints the guide with the three
      typed rules and no unsubstituted placeholder.
