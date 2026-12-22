# 08: Autosave and crash recovery

**Spec:** `../spec.md`

**What to build:** If the app crashes, I am offered my work back at the next launch. Autosave never changes the file I saved myself.

**Blocked by:** 07 (Save, open and new project)

**Status:** ready-for-agent

- [ ] Unsaved changes are regularly written to a separate recovery file
- [ ] After a crash, the next launch offers to restore the work
- [ ] After a normal quit, nothing is offered
- [ ] My own project file changes only when I save
- [ ] A damaged recovery file does not prevent the app from starting
- [ ] Autosave does not cause audio dropouts
- [ ] Core tests cover restoring and the untouched project file
