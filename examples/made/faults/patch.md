# Faults of the kernel that the designs of `patch` met

## Smooth patches follow a waved border less exactly the more waves it has

A round wall of 24 mm radius with 5 waves of 1.5 mm to each side, closed by `filled` with `Smooth::Tangent`: refused, because the
finest patch (64 cells) stays 0.0012 to 0.0021 mm beside the border, more than the 0.001 mm that was asked for; with 8 waves of
2 mm it stays 0.013 mm beside it. The error says so, and nothing wrong comes out. It is a limit, not a wrong result.
