# Notes (entry.dy)

- Approach: a gait generator in Dyno. Two-link leg geometry puts each foot on a path under its hip (the standing foot moves back, the swinging foot lifts and moves forward), in a 10 ms loop. Every number is a `setting`, so a search can try values without building again.
- Feedback comes only from the balance sense: the standing hip turns with the trunk's lean, the standing ankle presses against tipping, the swinging foot comes down further out or forward when the body tips, the hip yaw steers back to heading zero, and the arms swing with the steps.
- What walks: very quick, short steps (a left and a right step in 0.19 s, 4 cm of lift, a slight forward lean). At that pace the body has no time to tip sideways, so almost no sway is needed. It ends up as a run of about 1.2 m/s.
- How the numbers were found: small grids by hand to find a gait that stays up, then a cross-entropy search over 24 settings at the full 20 s (score: metres plus half a point for staying up), first on seeds 1-2, then on seeds 1-5.
- Did not work: steps of 0.6 to 1.3 s with hip sway (rocked on the foot edges, down within 3 to 8 s); a slow weight shift without feedback; large rate (gyro) terms on foot placement (shook it down within a second; the search kept small ones); moving the feet by how far the ankles give way under load (`kzi`, left at 0); a trunk feedback with the wrong sign for a while.
- Also did not work: a first search scored by metres alone on a slow gait. It learned to lunge and fall at about 1.5 m.
- Result: seeds 0-4 mean 24.16 m, all five upright at 20 s. On 15 seeds the search never saw (6-20): mean 23.98 m, all upright, 23.4 to 25.1 m.
- Runs used: 3,911 of 4,000 (`runs.log`).
- Other files here are mine: `srch.py`, `cem.py`, `bake.py` (search helpers that call `run.py` as it is), `cand*.dy`, `c2.dy`, `probe.dy`, `entry[AC].dy` (earlier versions), `*.json` and `*.log` (search state).
