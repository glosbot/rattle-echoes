# Curves of a sketch thrown onto a face

The curves themselves were always right: wrapped lengths stay, checked for 26 curves on one cone and 14 on another,
also far around it and wound more than once.

## OpenCascade reads grooves along such curves inside out

The first version of the designs laid the cords into grooves (`cut` with the cords). `Mesh::check` and the measure of the
kernel found nothing wrong, but OpenCascade called faces of the grooves not valid in all three designs, for example one
face of the balcony of the lighthouse with 186.69 mm². It looks like the fault described in curve_on_surface.md. A second
proof of these volumes was NOT RUN. In the designs the cords now lie on the faces and touch them, without grooves.
also far around it and wound more than once. Two things about cords along such curves (`feature::pipe`, round section) are slow.

## Very slow around corners

The frame of a door, a closed run of four pieces with sharp corners wrapped around a cone (foot 16 mm, top 10 mm, 80 mm
high), as a cord of 1 mm with `PathCorners::Cut`: 15 mm of cord took 11.3 s, and 39 mm took 8.8 s. A round window of 16 mm,
one closed curve on the same cone, takes 0.13 s. A wire of 13 pieces and 353 mm over the rim of a lens took 46 s.

Should be: about as long as its pieces one by one, which take well under a second each.

## Slow along the exact curve

Twelve waves around a cylinder with a radius of 14 mm become a spline with very many knots (8030 where the waves are 2 mm
high), and a cord of 1 mm along 1.4 mm high ones takes 6.6 s.
Along a smooth curve through points of it, every 0.6 mm, it is much faster.

The designs therefore have no sharp corners in their cords, and the cords follow a smooth curve through many points beside
the exact answer. The lengths that are proven are those of the exact answer.
