# Faults of the kernel found with `thread`

## The grooves of taper pipe threads are up to 0.0005 mm beside the published shape

Smallest input: a cone on the z axis, radius 10.4775 mm at z = 0 and 10.8525 mm at z = 12, and `thread::shown` (or `mark`) of `R 1/2` outside, 12 mm long: `ground[0]` has the diameter 18.631724 mm.

- What should have: 18.631265 mm, from flanks of 27.5 degrees and the published H = 0.960237 P and r = 0.137278 P, and from a rounding of the sharp groove by OpenCascade.
- First cause, `feature/src/thread/sizes/pipe.rs`: R and Rc take the radius of the parallel threads, 0.137329 P. On the cone only 0.137278 P leaves the published h = 0.640327 P, because h = H - 2 r (1 / sin 27.5 - sqrt(1 + 1/32²)). That is 0.0002 mm in the diameter.
- Second cause, `feature/src/thread/profile.rs`: `radii` looks at both ends and the middle of each arc, but on a cone an arc reaches farthest beside its middle, in the direction (1, -grows). That is 0.00024 mm in the diameter.
- Not repaired: both changes were tried together, and `helpers_open_thread` then passes; but `threads_rod/pipe_on_a_cone`, `threads_rod/pipe_on_a_cone_as_tool` and `threads_cut/on_a_cone` have the old radius and the old diameter in their parameters and must be judged again with them. They belong to the page of the threads.
