Model: Claude Sonnet 5.6.
Approach: a clocked gait in Dyno. Foot paths to joint angles by two-link geometry; IMU tilt and tilt
rate move the next footfall, ankles and hips; heading plus a guessed sideways drift steer the hip yaw.
28 settings searched with my own CMA-ES (search.py) through arena.py: one seed per candidate first,
then three random seeds each, then the best eight compared on 16 more seeds (pick.py).
Did not work: the first hand-set values fell within 1.5 s; one-seed search gave fast but fragile gaits.
Result: seeds 0-4 mean 47.86 m, all upright. 3,811 of the 4,000 runs used.
