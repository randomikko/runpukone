# 10: Probability and ratchet

**Spec:** `../spec.md`

**What to build:** I make a loop vary by giving steps a probability, and make rolls by giving steps several hits.

**Blocked by:** 04 (Velocity, track length and swing), 07 (Save, open and new project)

**Status:** ready-for-agent

- [ ] Probability can be set from 0 to 100% per step
- [ ] Ratchet can be set from 1 to 4 hits per step
- [ ] Both are visible on the grid
- [ ] Probability is decided once each time the step comes up and applies to all its ratchet hits
- [ ] Ratchet hits are spaced evenly within the step, including with swing
- [ ] Both are saved in the project file
- [ ] Core tests cover 0%, 100%, a fixed random seed for values in between, and exact ratchet positions
