# Haiku entry notes

Approach: open-loop gait in joint space. Each leg is a phase of one cycle: hip pitch swings by `swing`, knee lifts by `lift` while the hip moves forward, ankle pitch is coupled to hip and knee to keep the foot level. Pelvis sways by hip and ankle roll (`lat`). Feedback from lean_forward / lean_left adds to hip pitch, ankle pitch and roll. All values are `setting`s, tuned by random search then hill climb on seed 0.
Standing pose is the zero pose (keyframe ctrl is zero). Standing with no gait holds perfectly.
Did not work: bending knees/ankles to offsets from the nominal pose (the start pose is zero, offsets topple it); ankle sign coupling other than ca=cb=-1; large feedback gains (above about 0.4 rad/rad) which pitch the body over in 0.3 s.
Result: the gait does NOT walk. Every seed falls at about 1.9 s after a forward lunge. Mean over seeds 0-4 = 1.089 m, all five runs "fell". The score counts the pelvis x at the fall, so it measures the lunge, not a walk.
Runs used: 429 of 4000 (runs.log has 429 lines at hand-in, including the 5 of the final check).
Not yet tried: a balance controller that tracks the pelvis, a staged start (stand, shift weight, then step), longer periods.
