# Faults met while writing the designs of `extend`

`extend` itself did what was asked in every case. One thing around it is slow.

## `thicken` of a part of a ball takes seconds

Smallest input: an arc of radius 100 mm from 10 to 48 degrees off the axis, turned a full turn into a surface body
(`revolve`, `solid: false`); its lower rim made longer by 55 mm with `Beyond::Surface`; then
`thicken(shapes, &longer, 1.0, true)`.

What came out: a sound solid after 3 to 9 seconds in a fast build, on a computer on which others were building.
What should have come out: the same solid in well under a second, as for the cone of the same size.

The design `pendant_lamps` therefore shows the shades as surfaces.
