# Catalog: what the kernel can do, shown by designs

Written by `examples/catalog.rs`, never by hand. 629 designs for 157 of 157 operations.

To learn an operation: read its paragraph, then the source of the design that is nearest to your task. *Calls* names the functions of the kernel in that file; `cargo doc` and the README of their crate tell the rest. What stands under *Not built yet* is refused by the kernel with an error, so do not plan with it.

- [Sketch: curves](#sketch-curves): `point` `line` `rectangle` `polygon` `slot` `circle` `arc` `ellipse` `conic` `fitted_spline` `control_spline` `blend_curve` `helix` `curve_on_surface` `text` `import_svg`
- [Sketch: changing curves](#sketch-changing-curves): `sketch_fillet` `sketch_chamfer` `sketch_trim` `sketch_offset` `sketch_shift` `sketch_pattern` `sketch_project` `project_to_surface` `spun_profile` `sketch_auto`
- [Sketch: rules and dimensions](#sketch-rules-and-dimensions): `constraints` `dimensions` `sketch_solve`
- [Flat areas](#flat-areas): `areas` `area_boolean` `area_offset` `area_hull` `medial_axis`
- [Making solids](#making-solids): `extrude` `revolve` `sweep` `sweep_solid` `pipe` `loft` `rib` `hole` `thread` `coil` `emboss` `boss` `box` `wedge` `cylinder` `sphere` `torus` `elliptical` `half_space` `polyhedron` `from_faces` `hull` `minkowski` `evolved` `mould` `snap` `lip` `rest` `grille` `deform`
- [Rounding, bevelling, hollowing](#rounding-bevelling-hollowing): `fillet` `fillet_face` `chamfer` `shell` `draft` `round_all`
- [Joining and cutting](#joining-and-cutting): `boolean` `split_body` `split_face` `section_curve` `contact` `general_fuse` `periodic`
- [Pulling and repairing faces](#pulling-and-repairing-faces): `history` `offset_face` `move_face` `replace_face` `delete_face` `merge_faces` `feature_find` `heal` `check` `convert_shape` `open_face`
- [Surfaces](#surfaces): `patch` `ruled` `surface_offset` `thicken` `extend` `trim_surface` `stitch` `reverse` `surface_through`
- [Patterns and places](#patterns-and-places): `pattern_row` `pattern_circle` `pattern_path` `mirror` `move` `scale` `arrange` `construction` `pattern_places`
- [Curves and surfaces themselves](#curves-and-surfaces-themselves): `best_plane` `nurbs_edit` `approximate` `recognise` `nearest` `curve_crossing` `curve_properties` `tangent_figures` `crossing` `curve_offset` `curve_extend` `curve_cut` `surface_edit` `surface_convert` `surface_measure`
- [Measuring](#measuring): `mass` `box_around` `distance` `inside` `ray` `interference` `curvature_map` `measure`
- [Views and drawings](#views-and-drawings): `hidden_lines` `silhouette` `section_view` `wire_projection`
- [Triangle meshes](#triangle-meshes): `mesh_make` `mesh_boolean` `mesh_cut` `mesh_to_body` `mesh_repair` `mesh_reduce` `mesh_parts` `mesh_shell` `lattice`
- [Files](#files): `step` `stl` `3mf` `gltf` `dxf` `other_files`
- [Sheet metal](#sheet-metal): `flange` `lofted_flange` `hem` `fold` `sheet_corner` `sheet_form`
- [Free forms by hand](#free-forms-by-hand): `tspline`
- [Other steps of a document](#other-steps-of-a-document): `base_feature` `remove`

## Sketch: curves

### Point (`point`)

Puts points into a sketch. A point has no size of its own: it is a place where something else goes, such as a hole, a pin or the end of a line.

- Built: in the plane

**[Wall clock with pins](src/sketch_curves/point/wall_clock.rs)** (`point_wall_clock`). A clock without numbers. All its marks are points of one sketch: twelve on the inner circle for the hours, the others farther out for the minutes. A pin goes into the dial on each hour, and a small hole is drilled on each minute between them.

- Shows: in the plane
- Settings: Radius of the circle of hours 60 to 84 mm; Diameter of a pin 3 to 8 mm; Diameter of a minute hole 1 to 4 mm; Time 0 to 12 h
- Calls: `echoes_kernel::hole::at_points` `echoes_kernel::hole::hole` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::pattern::copies` `echoes_kernel::pattern::onto_points` `echoes_kernel::solid::sphere` `echoes_kernel::topology`

**[Star lamp](src/sketch_curves/point/star_lamp.rs)** (`point_star_lamp`). A round lamp that shows the northern sky. Each star is a point of the sketch, worked out from its place in the sky, and each point gets a hole: the brighter the star, the larger the hole. The yellow disc behind the plate shines through them.

- Shows: in the plane
- Settings: Turn of the sky 0 to 360 deg; Size of the stars 0.5 to 1.3; Millimetres for ten degrees of sky 16 to 23 mm; Distance between the parts 0 to 80 mm
- Calls: `echoes_kernel::hole::at_points` `echoes_kernel::hole::hole` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::topology`

**[Drilling jig](src/sketch_curves/point/drill_jig.rs)** (`point_drill_jig`). A jig saves measuring: hard steel bushings in a plate lead the drill to the right places of every part. The places are points of one sketch. The jig, the bushings and the part below all use the same points, so they fit without another dimension.

- Shows: in the plane
- Settings: Points on the circle 3 to 9; Radius of the circle 24 to 33 mm; Diameter of the drill 3 to 8 mm; Distance between the layers 25 to 80 mm
- Calls: `echoes_kernel::hole::at_points` `echoes_kernel::hole::hole` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::pattern::copies` `echoes_kernel::pattern::onto_points` `echoes_kernel::solid::cone` `echoes_kernel::topology`

### Line (`line`)

Draws a straight line in a sketch, between two points or from its middle and one end. The points can lie in the plane of the sketch or anywhere in space.

- Built: between two points; in space, off the plane; by its middle and one end

**[Truss bridge](src/sketch_curves/line/truss_bridge.rs)** (`line_truss_bridge`). A model bridge. Each side wall is a plate cut along straight lines: the outline and a row of triangular windows. The rods on top follow lines that leave the plane of the side wall, and each cross beam below the road is a line drawn from its middle.

- Shows: between two points; in space, off the plane; by its middle and one end
- Settings: Bays of the bridge 3 to 6; Height between the chord lines 42 to 68 mm; Width of every bar 5 to 8 mm; Radius of the window corners 1 to 4 mm; Width of the bridge 52 to 90 mm
- Calls: `echoes_kernel::edge::fillet` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::sketch::areas` `echoes_kernel::sketch::shapes::line` `echoes_kernel::sketch::shapes::line_by_middle` `echoes_kernel::solid::extrude` `echoes_kernel::solid::sphere` `echoes_kernel::topology`

**[Set square](src/sketch_curves/line/set_square.rs)** (`line_set_square`). A set square with a ruler along its long edge and a protractor around its middle. A short line makes each mark: a ruler mark is drawn from its middle and its end on the edge, a protractor ray between two points. The marks are cut into the face and filled black.

- Shows: between two points; by its middle and one end
- Settings: Angle at the left corner 30 to 60 deg; Space between ruler marks 2 to 5 mm; Degrees between protractor rays 5 to 15; Thickness 3 to 6 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::edge::chamfer` `echoes_kernel::measure` `echoes_kernel::sketch::areas` `echoes_kernel::sketch::shapes::line` `echoes_kernel::sketch::shapes::line_by_middle` `echoes_kernel::sketch::shapes::outline` `echoes_kernel::solid::extrude` `echoes_kernel::topology`

**[Rod lamp](src/sketch_curves/line/ruled_lamp.rs)** (`line_ruled_lamp`). A table lamp with a shade of straight rods between two rings. Each rod is one line of the sketch, from a point on the lower ring to a point further round on the upper one. All rods are straight, and together they form a curved shade with a waist.

- Shows: in space, off the plane; by its middle and one end
- Settings: Turn of the upper ring 40 to 120 deg; Rods in each set 8 to 20; Height of the shade 90 to 150 mm; Radius of the lower ring 50 to 65 mm; Radius of the upper ring 42 to 60 mm
- Calls: `echoes_kernel::join` `echoes_kernel::sketch::shapes::line` `echoes_kernel::sketch::shapes::line_by_middle` `echoes_kernel::solid::cone` `echoes_kernel::solid::sphere`

### Rectangle (`rectangle`)

Draws the four lines of a rectangle at once: along the axes of the sketch from two corners or from its middle, or turned in any direction from three corners.

- Built: by two corners; by three corners, turned; by its middle

**[Window with shutter](src/sketch_curves/rectangle/window.rs)** (`rectangle_window`). A window in a piece of wall. The wall, the frame and each sash are two or more rectangles, one inside the other. The panes are rectangles drawn around their middles, and the slats of the shutter are turned rectangles.

- Shows: by two corners; by three corners, turned; by its middle
- Settings: Width of the opening 120 to 180 mm; Height of the opening 110 to 160 mm; Panes in each sash 1 to 4; Slope of the slats 15 to 60 deg; Opening of the right sash 0 to 100 deg
- Calls: `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::sketch::areas` `echoes_kernel::sketch::shapes::rectangle` `echoes_kernel::sketch::shapes::rectangle_about` `echoes_kernel::sketch::shapes::rectangle_turned` `echoes_kernel::solid::extrude` `echoes_kernel::turn`

**[Split keyboard](src/sketch_curves/rectangle/split_keyboard.rs)** (`rectangle_split_keyboard`). A keyboard in two halves. The switches sit in square holes of a plate. The holes and keys under the fingers are rectangles around their middles; the keys under the thumbs are turned rectangles, given by three corners; plate and case are rectangles by two corners.

- Shows: by two corners; by three corners, turned; by its middle
- Settings: Columns of keys in each half 4 to 6; Turn from one thumb key to the next 0 to 24 deg; Stagger of the columns 0 to 1.5; Distance between the layers 14 to 40 mm
- Calls: `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::sketch::areas` `echoes_kernel::sketch::shapes::rectangle` `echoes_kernel::sketch::shapes::rectangle_about` `echoes_kernel::sketch::shapes::rectangle_turned` `echoes_kernel::solid::extrude`

**[Fuse cabinet](src/sketch_curves/rectangle/fuse_cabinet.rs)** (`rectangle_fuse_cabinet`). A small electrical cabinet with breakers on slotted rails. The door stands beside it. In a cabinet every part has its place in the middle of something, so each rectangle is drawn from its middle to one corner.

- Shows: by its middle
- Settings: Breakers on each rail 4 to 9; Rails 1 to 3; Gap between door and cabinet 10 to 60 mm; Depth of the cabinet 45 to 70 mm
- Calls: `echoes_kernel::measure` `echoes_kernel::sketch::areas` `echoes_kernel::sketch::shapes::rectangle_about` `echoes_kernel::solid::extrude`

### Regular polygon (`polygon`)

Draws a polygon whose sides are all equally long and whose angles are all the same, around or inside a circle, or with one side given.

- Built: around or inside a circle, any number of sides; by one side

**[Bolt, nut and spanner](src/sketch_curves/polygon/bolt_and_spanner.rs)** (`polygon_bolt_and_spanner`). A screw joint pulled apart. The bolt head, the nut and the hole of the spanner come from the same regular polygon around a circle, so the circle is the width across the flat sides: the number that names a spanner.

- Shows: around or inside a circle, any number of sides
- Settings: Thread (M12, M10, M8); Sides of the head and nut 4 to 8; Distance between the parts 8 to 26 mm; Turn of the nut and spanner -40 to 70 deg
- Calls: `echoes_kernel::common` `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::sketch::areas` `echoes_kernel::sketch::shapes::polygon` `echoes_kernel::solid::cone`

**[Pencil cup](src/sketch_curves/polygon/pencil_cup.rs)** (`polygon_pencil_cup`). A cup with sharpened pencils. The wall of the cup and the body of each pencil are regular polygons inside a circle: the circle says how much room the shape takes, its corners lie on it. A sharpener cuts a cone, which leaves the wavy edge where the paint ends.

- Shows: around or inside a circle, any number of sides
- Settings: Sides of the cup 5 to 14; Pencils 3 to 7; Radius of the circle around the cup 32 to 44 mm; Radius of the circle around a pencil 3.5 to 5.5 mm
- Calls: `echoes_kernel::common` `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::sketch::areas` `echoes_kernel::sketch::shapes::polygon` `echoes_kernel::solid::cone`

**[Tile puzzle](src/sketch_curves/polygon/tile_tray.rs)** (`polygon_tile_tray`). A puzzle of hexagons, squares and triangles that fill a flower without a gap. The first hexagon is drawn from one of its sides, and every other tile from a side that it shares with a neighbour, so all sides are equally long and fit.

- Shows: by one side; around or inside a circle, any number of sides
- Settings: Length of every side 14 to 22 mm; Sides of the tray 6 to 14; Height of the lifted tiles 0 to 35 mm; Play between the tiles 0.4 to 1.6 mm
- Calls: `echoes_kernel::join` `echoes_kernel::sketch::areas` `echoes_kernel::sketch::shapes::polygon` `echoes_kernel::sketch::shapes::polygon_on_side` `echoes_kernel::solid::extrude`

### Slot (`slot`)

Draws a slot, the outline that a round cutter leaves on its way: straight or bent along an arc. A screw or an axle can move in it and is held at its sides.

- Built: straight: by the centres, by the middle, by the whole length; bent along an arc: by three points, by the centre

**[Adjustable motor bracket](src/sketch_curves/slot/motor_bracket.rs)** (`slot_motor_bracket`). A motor that drives a belt must be moved until the belt is tight. Here it tilts about one screw while the three other screws and the shaft run in slots that are bent about that screw. The base slides on straight slots. The orange sketch on the left is what the upright plate was made from.

- Shows: straight: by the centres, by the middle, by the whole length; bent along an arc: by three points, by the centre
- Settings: Tilt of the motor -8 to 8 deg; Slide of the bracket -14 to 14 mm; Width of the screw slots 5.2 to 7 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::sketch::shapes` `echoes_kernel::turn`

**[Belt tensioner](src/sketch_curves/slot/belt_tensioner.rs)** (`slot_belt_tensioner`). A flat belt must stay tight. The right pulley sits in a straight slot and can be pulled outwards. A little wheel on a swinging arm presses the belt down from above, and a screw in a bent slot locks the arm.

- Shows: straight: by the centres, by the middle, by the whole length; bent along an arc: by three points, by the centre
- Settings: Angle of the arm below level 110 to 132 deg; Wheel from the pivot of the arm 52 to 58 mm; Pulley centres apart 134 to 154 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::sketch::areas` `echoes_kernel::sketch::shapes`

**[Mitre gauge](src/sketch_curves/slot/mitre_gauge.rs)** (`slot_mitre_gauge`). It holds a board at an angle while it is pushed past a saw blade. The head turns on a pin, and a knob fixed to the bar holds it in a slot bent around that pin. The fence and the stop sit in straight slots.

- Shows: straight: by the centres, by the middle, by the whole length; bent along an arc: by three points, by the centre
- Settings: Angle of the head -45 to 45 deg; Push of the bar -40 to 20 mm; Place of the stop 45 to 85 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::sketch::shapes` `echoes_kernel::turn`

### Circle (`circle`)

Draws a circle: from its centre and radius, through points, or so that it touches curves that are there already.

- Built: by centre and radius; through two points, through three points; touching two curves with a given radius; touching three curves (lines, circles, splines); circle, arc and ellipse through points

**[Gear pump with gasket and cover](src/sketch_curves/circle/pump_cover.rs)** (`circle_pump_cover`). Two gear wheels carry oil around their housing, and a thin gasket seals the cover. The outline of all three parts is made of circles: one around each wheel and each screw, joined by circles of a given radius that touch two of them. The sight glass is the largest circle that fits between three curves.

- Shows: by centre and radius; through two points, through three points; touching two curves with a given radius; touching three curves (lines, circles, splines); circle, arc and ellipse through points
- Settings: Radius of the blends 5 to 16 mm; Distance between the parts 30 to 60 mm; Diameter of the screw holes 6 to 9 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::sketch::shapes::touch::circles`

**[Ball bearing in its housing](src/sketch_curves/circle/ball_bearing.rs)** (`circle_ball_bearing`). A bearing lets a shaft turn with little friction. This one has no cage and holds as many balls as fit. The first ball touches both races and a line, every next one touches both races and its neighbour. The races and the housing are circles too.

- Shows: by centre and radius; through two points, through three points; touching three curves (lines, circles, splines)
- Settings: Diameter of the balls 10 to 16 mm; Diameter of the shaft 30 to 50 mm; Cut a quarter away on or off
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::moved` `echoes_kernel::sketch::areas` `echoes_kernel::sketch::shapes::touch::circles` `echoes_kernel::solid::revolve` `echoes_kernel::solid::sphere`

**[Rose window](src/sketch_curves/circle/rose_window.rs)** (`circle_rose_window`). An old kind of stone window is a flat slab with round holes of many sizes. The petals touch the rim and two bars that run out from the middle. The small lights between them touch three circles, so that they sit snugly. Coloured glass fills every hole.

- Shows: by centre and radius; through two points, through three points; touching three curves (lines, circles, splines)
- Settings: Number of petals 6 to 12; Width of the stone bars 3 to 6 mm; Size of the middle light 0.5 to 0.8
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::moved` `echoes_kernel::sketch::shapes::touch::circles`

### Arc (`arc`)

Draws a piece of a circle: by its centre, through three points, onwards from another curve without a corner, or standing off the plane of the sketch.

- Built: by centre, start and angle; through three points; off the plane of the sketch; by centre, start and end; going on from a curve without a corner

**[Carabiner on an eye bolt](src/sketch_curves/arc/carabiner.rs)** (`arc_carabiner`). A climbing hook must be smooth, because a corner would cut the rope and break first. Its bar is one line followed by arcs that each go on without a corner. The rope is looped around it with an arc that stands off the plane of the sketch.

- Shows: going on from a curve without a corner; off the plane of the sketch
- Settings: Opening of the gate 0 to 28 deg; Half length of the straight back 22 to 40 mm; Diameter of the bar 8 to 12 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::sketch::paths` `echoes_kernel::sketch::shapes` `echoes_kernel::turn`

**[Cam with a roller follower](src/sketch_curves/arc/cam.rs)** (`arc_cam`). A cam turns a round movement into an up and down one. Its outline is one arc around the shaft, two long flanks and a nose, each going on from the one before without a corner, so that the roller runs on it without a jolt. The top of the back plate is an arc through three points.

- Shows: by centre, start and angle; through three points; going on from a curve without a corner
- Settings: Turn of the cam 0 to 360 deg; Lift of the follower 6 to 16 mm; Radius of the nose 5 to 10 mm; Radius of the flanks 50 to 120 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::sketch::areas` `echoes_kernel::sketch::shapes` `echoes_kernel::turn`

**[Arched garden door](src/sketch_curves/arc/garden_door.rs)** (`arc_garden_door`). A round-headed door in a stone wall. The opening is an arc through three points, the door follows it with an arc from its centre, and the band of stones is an arc by its start and angle. The handle is an arc that stands out of the plane of the door.

- Shows: through three points; by centre, start and end; by centre, start and angle; off the plane of the sketch; going on from a curve without a corner
- Settings: Width of the opening 74 to 110 mm; Height of the arch 18 to 36 mm; Opening of the door 0 to 80 deg
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::sketch::areas` `echoes_kernel::sketch::paths` `echoes_kernel::sketch::shapes` `echoes_kernel::turn`

### Ellipse (`ellipse`)

Draws an ellipse, or a piece of one, into a sketch. It is given by its centre, the end of one axis and half of the other one; a piece ends at two angles or at two directions.

- Built: whole; a piece by angles, a piece by its ends

**[Oval pipe joint](src/sketch_curves/ellipse/oval_flange.rs)** (`ellipse_oval_flange`). Exhaust and air ducts are often flattened so that they fit under a floor. This joint of an oval duct has two flanges, a gasket and bolts. Every edge of the opening and of the rim is a whole ellipse.

- Shows: whole
- Settings: Half the width of the bore 42 to 65 mm; Half the height of the bore 22 to 40 mm; Width of the flange rim 24 to 32 mm; Bolts 6 to 12; Explode distance 0 to 50 mm
- Calls: `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::sketch::areas` `echoes_kernel::sketch::shapes::circle as sketch_circle` `echoes_kernel::sketch::shapes::ellipse`

**[Ellipse trammel](src/sketch_curves/ellipse/trammel.rs)** (`ellipse_trammel`). A drawing tool for ovals: two sliders run in grooves at right angles, and one rod holds both of them and a pencil. Whatever the angle of the rod, the pencil stays on the same ellipse. The part already drawn is a piece of the ellipse up to the pencil.

- Shows: a piece by angles, a piece by its ends
- Settings: Angle of the rod 10 to 350 deg; Half the long axis 100 to 125 mm; Half the short axis 55 to 75 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::sketch::shapes::ellipse_between` `echoes_kernel::sketch::shapes::ellipse_swept` `echoes_kernel::solid::cone`

**[Elliptic rolling wheels](src/sketch_curves/ellipse/rolling_wheels.rs)** (`ellipse_rolling_wheels`). Two equal ellipses, each on a shaft in one of its focal points, roll on each other without slipping. The first turns evenly, the second now slowly and now fast. A rod of fixed length joins the two other focal points, so the wheels stay in touch.

- Shows: whole; a piece by angles, a piece by its ends
- Settings: Turn of the crank -115 to 115 deg; Short axis as part of the long one 0.65 to 0.9; Thickness of the wheels 6 to 14 mm
- Calls: `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::sketch::areas` `echoes_kernel::sketch::shapes::circle` `echoes_kernel::sketch::shapes::ellipse` `echoes_kernel::sketch::shapes::ellipse_between` `echoes_kernel::sketch::shapes::ellipse_swept` `echoes_kernel::sketch::shapes::line`

### Conic arc (parabola, hyperbola, by rho) (`conic`)

Draws a piece of an ellipse, a parabola or a hyperbola. A parabola and a hyperbola are curves of their own; a conic between two ends is set by their tangents and its fullness.

- Built: by two ends, their tangents and a fullness (rho); parabola and hyperbola as curves of their own; by its fullness: ellipse, parabola, hyperbola

**[Solar cooker](src/sketch_curves/conic/solar_cooker.rs)** (`conic_solar_cooker`). Every ray that comes in along the axis of a parabola is mirrored through one point, its focus. A pot stands there and gets the light of the whole dish. The dish is a parabola turned about its axis, with a quarter left out so that the rays can be seen.

- Shows: by two ends, their tangents and a fullness (rho); parabola and hyperbola as curves of their own
- Settings: Focal length 36 to 70 mm; Radius of the dish 70 to 100 mm; Tilt towards the sun 0 to 35 deg
- Calls: `echoes_kernel::cut` `echoes_kernel::moved` `echoes_kernel::sketch::shapes` `echoes_kernel::solid::revolve` `echoes_kernel::solid::sphere` `echoes_kernel::turn`

**[Cooling tower](src/sketch_curves/conic/cooling_tower.rs)** (`conic_cooling_tower`). Warm water cools in a tall chimney whose side is a hyperbola. The narrow waist speeds up the air, and the wide foot lets it in between the legs. The shell is that one curve, turned about the axis.

- Shows: parabola and hyperbola as curves of their own
- Settings: Radius of the waist 30 to 46 mm; Height of the waist 110 to 150 mm; Radius at the foot 60 to 76 mm; Part of the shell left out 0 to 150 deg
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::solid::revolve`

**[Bridge with three arches](src/sketch_curves/conic/arch_bridge.rs)** (`conic_arch_bridge`). All three arches start upright at the piers and are level at the crown. Only their fullness differs: the low one is a piece of an ellipse, the middle one a parabola and the full one a hyperbola.

- Shows: by two ends, their tangents and a fullness (rho); by its fullness: ellipse, parabola, hyperbola
- Settings: Fullness of the left arch 0.15 to 0.4; Fullness of the right arch 0.6 to 0.85; Height of the arches 50 to 74 mm
- Calls: `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::sketch::shapes`

### Spline through points (`fitted_spline`)

Draws a smooth curve that goes exactly through a row of points. At a point one can also say in which direction the curve has to run.

- Built: open, ends free; closed; with a given direction at an end; closed with a given direction; with a given curvature at an end; open with directions at any point

**[Table lamp](src/sketch_curves/fitted_spline/lamp.rs)** (`fitted_spline_lamp`). A lamp whose foot and shade are turned from two profiles. Each profile is a spline that goes through a few points. The foot is free at its ends; at the lower rim of the shade a direction says how the curve sets off.

- Shows: open, ends free; with a given direction at an end
- Settings: Radius of the belly of the foot 26 to 42 mm; Direction at the rim of the shade -35 to 55 deg; Radius of the shade at the rim 50 to 62 mm
- Calls: `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::sketch::areas` `echoes_kernel::solid::revolve` `echoes_kernel::solid::sphere`

**[Small stringed instrument](src/sketch_curves/fitted_spline/instrument.rs)** (`fitted_spline_instrument`). A travel instrument with a shape of its own. The whole outline of its body is one closed spline through fourteen points; back, sides and top all come from it. The sound hole, bridge and neck complete it.

- Shows: closed
- Settings: How deep the waist goes in 0 to 14 mm; Depth of the body 18 to 34 mm; Radius of the sound hole 10 to 22 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::sketch::areas` `echoes_kernel::sketch::shapes`

**[Frames of a model boat](src/sketch_curves/fitted_spline/hull.rs)** (`fitted_spline_hull`). A small boat hull on its stand, planked on the far side only, so that one sees inside. Each frame is made of splines through a few points, with a direction where the curve has to run a certain way. The gunwale is one closed spline with a direction at bow and stern.

- Shows: closed with a given direction; open with directions at any point
- Settings: Lean of a frame at the deck edge -12 to 30 deg; Direction at the bow, from the middle line 35 to 90 deg; Depth of the hull 30 to 48 mm; Width of the hull 0.8 to 1.25
- Calls: `echoes_kernel::sketch::areas` `echoes_kernel::solid::loft`

**[Playground slide](src/sketch_curves/fitted_spline/slide.rs)** (`fitted_spline_slide`). The side profile of the chute is a spline from the platform to the arc. It leaves the platform straight and is told to arrive at the run-out arc with the very bend of that arc, so a child feels no jerk where they meet.

- Shows: with a given curvature at an end
- Settings: Radius of the run-out arc 500 to 1600 mm; Fall of the chute where the arc begins 15 to 30 deg; Height of the platform 1000 to 1500 mm
- Calls: 

### Spline pulled by its points (`control_spline`)

Draws a smooth curve that is pulled towards a row of points, without going through most of them. Moving one point changes only the part of the curve near it.

- Built: degree 3 and 5, open; an exact NURBS curve put into a sketch; as a sketch curve whose length and nearest point can be asked by a program

**[Computer mouse](src/sketch_curves/control_spline/mouse.rs)** (`control_spline_mouse`). A mouse whose whole shape comes from three sketches: seen from the side, from the front and from above. Each is a spline of degree 3 that is pulled by a few points. Where the three prisms overlap is the shell, with buttons and a wheel.

- Shows: degree 3 and 5, open
- Settings: Height of the point at the back 36 to 56 mm; How far one point pulls the thumb side in 0 to 14 mm; Height of the point at the front 14 to 30 mm; Show the points and their lines on or off
- Calls: `echoes_kernel::common` `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::sketch::areas`

**[Propeller](src/sketch_curves/control_spline/propeller.rs)** (`control_spline_propeller`). A propeller for a small fan drive. The section of a blade is drawn with two splines of degree 5, each pulled by seven points: round at the nose, thin at the back. The section is swept outwards, turns on its way and gets smaller. The nose cap of the hub is a degree 5 spline, too.

- Shows: degree 3 and 5, open
- Settings: Thickness of the section 2.5 to 6 mm; How far the section is bent 0 to 4 mm; Number of blades 3 to 6; Twist of a blade 10 to 36 deg
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::pattern::circle` `echoes_kernel::sketch::areas` `echoes_kernel::solid::revolve` `echoes_kernel::solid::sweep`

**[Cam with roller follower](src/sketch_curves/control_spline/cam.rs)** (`control_spline_cam`). A cam on a shaft lifts a roller as it turns. Its two round parts are circle arcs written as NURBS curves: points that pull the curve, each with a weight, so that the curve is a circle exactly and not only nearly. The curves go into the sketch as they are, and two straight lines join them.

- Shows: an exact NURBS curve put into a sketch
- Settings: Turn of the cam 0 to 360 deg; Lift of the follower 6 to 14 mm; Radius of the nose 6 to 12 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::sketch::areas` `echoes_kernel::sketch::shapes` `echoes_kernel::solid::extrude`

**[Curved light rail](src/sketch_curves/control_spline/light_rail.rs)** (`control_spline_light_rail`). The rail over a long table is one control spline in a sketch. The sketch tells its length, so the right length can be ordered; it says where each lamp hangs at even steps along the curve, and where the stay from every ceiling hook has to meet the rail, which is the nearest place to the hook.

- Shows: as a sketch curve whose length and nearest point can be asked by a program
- Settings: How far the rail swings out 60 to 320 mm; Lamps 3 to 8; How far the rail hangs below the ceiling 150 to 400 mm
- Calls: `echoes_kernel::sketch::ask` `echoes_kernel::solid::cone` `echoes_kernel::solid::sphere` `echoes_kernel::solid::sweep`

### Curve that joins two curves smoothly (`blend_curve`)

Draws one curve that joins the ends of two others, in the same direction there or with the same bend as well, so that nobody sees the joint.

- Built: same direction at both ends (G1); same bend at both ends (G2)

**[Disc cam with smooth flanks](src/sketch_curves/blend_curve/cam_disc.rs)** (`blend_curve_cam_disc`). A cam whose two flanks are curves that join the base arc to the nose arc. With the same direction only, the bend of the outline jumps where a flank meets an arc and the roller gets a knock. With the same bend the curvature runs on without a break. Beside the cam both outlines carry a comb of teeth: each tooth is as long as the outline bends at its foot.

- Shows: same direction at both ends (G1); same bend at both ends (G2)
- Settings: Flanks of the cam (same bend at both ends (G2), same direction at both ends (G1)); Pull of the flanks 0.9 to 1.4; Radius of the nose 6 to 11 mm; Lift of the follower 9 to 16 mm; Turn of the cam 0 to 360 deg
- Calls: `echoes_kernel::curve::blend` `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::turn`

**[Coolant tubes from pump to heat exchanger](src/sketch_curves/blend_curve/coolant_line.rs)** (`blend_curve_coolant_line`). Every port of the pump, the heat exchanger and the tank points its own way. Each tube leaves its port straight and is one joining curve in space to the next port. The two wide tubes go on with the same bend as the straight stubs, which are flat; the thin vent only goes on in the same direction, so it starts to bend at once.

- Shows: same bend at both ends (G2); same direction at both ends (G1)
- Settings: Pull at the ports 0.8 to 1.4; Sideways offset of the exchanger -10 to 60 mm; Height of the exchanger 45 to 90 mm
- Calls: `echoes_kernel::curve::blend` `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::solid::pipe`

**[Carafe with a handle](src/sketch_curves/blend_curve/carafe.rs)** (`blend_curve_carafe`). The outline of a carafe is drawn as a flat floor, the arc of the belly and the straight neck. Joining curves flow from one to the next with the same bend, so that light slides over the glass without a break. The outline is turned around the axis. The handle is one curve from the neck to the belly that only goes on in the same direction.

- Shows: same bend at both ends (G2); same direction at both ends (G1)
- Settings: Pull at the shoulder 0.8 to 1.4; Pull at the foot 0.7 to 1.1; Pull of the handle 0.9 to 1.5; Thickness of the glass 1.5 to 3.5 mm
- Calls: `echoes_kernel::curve::blend` `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::moved` `echoes_kernel::solid::pipe` `echoes_kernel::solid::revolve`

### Helix and spiral (`helix`)

Makes a curve that winds around an axis: up a cylinder or a cone like a screw, or flat like a spiral. Other operations then run a wire, a rail or a tube along it.

- Built: helix on a cylinder: pitch and turns, left and right handed; helix on a cone, with a pitch that changes; flat spiral

**[Push button with a conical spring](src/sketch_curves/helix/push_button.rs)** (`helix_push_button`). A push button cut open. Its spring is a round wire that follows a helix on a cone: it winds upwards and inwards, and the distance between the turns changes on the way. A conical spring can be pressed very flat, because its turns can slide into each other.

- Shows: helix on a cone, with a pitch that changes
- Settings: How far the button is pressed 0 to 6 mm; Turns of the spring 3 to 5; Pitch at the top compared with the bottom 0.5 to 1.6; Thickness of the wire 0.8 to 1.2 mm; Winding (Right hand, Left hand)
- Calls: `echoes_kernel::measure` `echoes_kernel::solid::cone` `echoes_kernel::solid::pipe` `echoes_kernel::solid::revolve`

**[Spiral staircase, model 1:50](src/sketch_curves/helix/spiral_stair.rs)** (`helix_spiral_stair`). A model of a staircase around a column, a fiftieth of its real size. Its handrail is a brass tube bent along a helix: it goes around the column and climbs evenly, with the same height gained on every turn. Each step is turned and lifted by the same share of a turn, so the posts all have the same length.

- Shows: helix on a cylinder: pitch and turns, left and right handed
- Settings: Turns of the stair 0.75 to 2; Height gained in one turn 48 to 60 mm; Steps in one turn 12 to 16; Winding (Right hand, Left hand)
- Calls: `echoes_kernel::measure` `echoes_kernel::solid::pipe`

**[Spiral antenna](src/sketch_curves/helix/antenna.rs)** (`helix_antenna`). A radio antenna as it is printed on a circuit board. Each of its two arms is a flat spiral: it winds outwards in one plane and its turns keep the same distance. The second arm is the first one turned by half a turn, so the two lie between each other.

- Shows: flat spiral
- Settings: Turns of each arm 1.5 to 3; From one turn to the next 6 to 9 mm; Width of the copper 1 to 2.5 mm; Winding (To the left, To the right)
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::sweep` `echoes_kernel::turn`

### Curves on a face (`curve_on_surface`)

Draws a curve flat, as on a map, and lays it onto a face: the two directions of the drawing become the two directions of the surface.

- Built: drawn in the parameters of the surface; line of constant parameter through a point of a face, linked to it

**[Ball with a stitched seam](src/sketch_curves/curve_on_surface/stitched_ball.rs)** (`curve_on_surface_stitched_ball`). Two equal pieces of leather cover this ball. Their seam is drawn flat, with the angle around the ball to the right and the angle above its middle upwards, and then laid onto the ball. The groove follows it, and every red stitch goes from one place of the drawing to another.

- Shows: drawn in the parameters of the surface
- Settings: Highest place of the seam 50 to 72 deg; Pairs of stitches 16 to 48; Thickness of the thread 0.5 to 1 mm; Width of the groove 0.5 to 2 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::solid::sphere` `echoes_kernel::solid::sweep`

**[Coil on a ring core](src/sketch_curves/curve_on_surface/ring_coil.rs)** (`curve_on_surface_ring_coil`). A choke with two windings, as it sits in many power supplies. Drawn flat, with the angle around the ring to the right and the angle around its round section upwards, each winding is one straight line. Laid onto the ring, the line becomes evenly spaced turns of copper wire.

- Shows: drawn in the parameters of the surface
- Settings: Turns of each winding 3 to 11; Part of the ring under one winding 110 to 155 deg; Thickness of the wire 0.5 to 1.5 mm; Thickness of the core 6 to 10 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::solid::pipe` `echoes_kernel::solid::torus`

**[Mountain model with a trail](src/sketch_curves/curve_on_surface/mountain_trail.rs)** (`curve_on_surface_mountain_trail`). A relief of a mountain for the wall of a hut. The trail is drawn on the flat map, from the car park through the bends to the summit, and laid onto the free surface of the land. It goes up and down with the ground without anybody having drawn a height.

- Shows: drawn in the parameters of the surface
- Settings: Height of the mountain 15 to 45 mm; Width of the bends 0.3 to 1.2; Width of the trail 1 to 3 mm; Height of the map above the land 60 to 110 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::file::faces::sew` `echoes_kernel::join` `echoes_kernel::solid::cone` `echoes_kernel::solid::pipe`

**[Lantern with glazed lines](src/sketch_curves/curve_on_surface/banded_lantern.rs)** (`curve_on_surface_banded_lantern`). A stoneware lantern with round windows. Its coloured lines are lines of the round wall itself: circles around it and straight lines up it, each through a chosen place. A window that lies in the way divides a line into pieces. The places are chosen on the plain pot and kept, so the lines are found again after the windows are cut.

- Shows: line of constant parameter through a point of a face, linked to it
- Settings: Windows 3 to 6; Size of a window 10 to 20 mm; Radius of the lantern 26 to 38 mm; Height of the lantern 50 to 80 mm; Width of a line 1.4 to 2.4 mm
- Calls: `echoes_kernel::curve::face_lines` `echoes_kernel::curve::face_lines_at` `echoes_kernel::curve::face_place` `echoes_kernel::cut` `echoes_kernel::solid::revolve` `echoes_kernel::topology`

**[Greenhouse with hoops and bars](src/sketch_curves/curve_on_surface/grow_tunnel.rs)** (`curve_on_surface_grow_tunnel`). A small model and a larger house with the same arched roof. Its hoops and bars are lines of the roof. Their places were chosen on the model and kept as two numbers each, over the arch and along the house.

- Shows: line of constant parameter through a point of a face, linked to it
- Settings: Width of the house 62 to 90 mm; Height of the house 30 to 50 mm; Length of the house 90 to 140 mm; Size of a vent 8 to 18 mm; Thickness of a bar 1.4 to 2.4 mm
- Calls: `echoes_kernel::curve::face_lines_at` `echoes_kernel::curve::face_place` `echoes_kernel::cut` `echoes_kernel::moved` `echoes_kernel::solid::extrude` `echoes_kernel::topology`

### Letters (`text`)

Sets words in any font of the computer and gives the exact outline of every letter: in a frame, beside a point or along any curve, ready to be raised from a body or cut into it.

- Built: in a box: left, centre, right; top, middle, bottom; several lines; along an arc or a line; bold and italic fonts, spacing; along a spline or an ellipse; underlined, stretched to the length of the path, mirrored along a path; right to left and joined scripts; along lines and around corners; ligatures, pairs and accents; in a frame, aligned, long words broken; beside a point, several lines, tabs; bold, slanted and narrow by computation; lines under and through; letters below each other; fonts of every kind; raised from flat and round faces or cut into them; bent around a cylinder or cone

**[Round office stamp](src/sketch_curves/text/office_stamp.rs)** (`text_office_stamp`). A rubber stamp with a wooden handle, and the print that it leaves. One text runs over the top of the ring, one below it, and both are stretched to the length of their arcs. The letters of the stamp are the mirror image, so that the print can be read.

- Shows: along an arc or a line; underlined, stretched to the length of the path, mirrored along a path; bold, slanted and narrow by computation; lines under and through
- Settings: Word in the middle (PAID, SENT, COPY, URGENT); Arc of the upper text 170 to 215 deg; Height of the letters on the ring 2.5 to 4 mm; Line at the word (Under it, Through it, None)
- Calls: `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::cone` `echoes_kernel::solid::sphere`

**[Front of an amplifier](src/sketch_curves/text/amplifier_panel.rs)** (`text_amplifier_panel`). The brushed front plate of a small amplifier. All words are cut into the metal and filled with black paint, as an engraver does it: a leaning title, numbers around two knobs, a table with tabs, columns of letters below each other, and notes in frames that break their lines by themselves.

- Shows: in a box: left, centre, right; top, middle, bottom; several lines; in a frame, aligned, long words broken; beside a point, several lines, tabs; bold, slanted and narrow by computation; lines under and through; letters below each other; raised from flat and round faces or cut into them
- Settings: Notes in their frames (Middle, Left, Right); Width of the frames 14 to 30 mm; Depth of the letters 0.5 to 1.5 mm; Strength of the title 0 to 2
- Calls: `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::relief::letters_straight`

**[Kitchen jars with labels](src/sketch_curves/text/kitchen_jars.rs)** (`text_kitchen_jars`). Two jars, a round jam pot and a pot for basil, labelled in two scripts. On the jars and on the pot the words are bent around the wall like a paper label. On the ball they are pushed straight onto it. Arabic letters join each other and run from right to left without any extra work.

- Shows: bent around a cylinder or cone; right to left and joined scripts; raised from flat and round faces or cut into them
- Settings: Second script (Arabic, Hebrew, None); Letters (Raised, Cut into the clay); Height of the letters 5 to 10 mm; How far they stand out or go in 0.5 to 2.5 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::relief::letters_straight` `echoes_kernel::relief::letters_wrapped` `echoes_kernel::solid::cone` `echoes_kernel::solid::sphere` `echoes_kernel::topology`

**[Sign of a harbour café](src/sketch_curves/text/cafe_sign.rs)** (`text_cafe_sign`). A wooden sign in the shape of a gable. One line of letters climbs the roof, goes around its corner and down again. The name stands over an oval plate, and what the café offers swims along a wave. Each line has another font, and pairs such as ff and fi become one letter where the font has that.

- Shows: along lines and around corners; along a spline or an ellipse; along an arc or a line; ligatures, pairs and accents; bold and italic fonts, spacing; fonts of every kind
- Settings: Height of the wave 0 to 7 mm; Slope of the roof 15 to 32 deg; Thickness of the letters 0.5 to 4 mm; Show the paths on or off
- Calls: `echoes_kernel::measure`

### Drawing from a file (`import_svg`)

Takes the outlines of an SVG or a DXF drawing for a sketch in millimetres. Circles, arcs, splines and Bézier curves stay exact; layers, blocks, copies, units and small gaps are taken care of on the way. Closed outlines, or what the file paints, become areas with their holes.

- Built: SVG paths as sketch curves; DXF lines, arcs, polylines, splines as sketch curves

**[Weather vane with a whale](src/sketch_curves/import_svg/weather_vane.rs)** (`import_svg_weather_vane`). A whale drawn with Bézier curves turns with the wind over the four quarters of the sky. Whale, arrow and letters are elements of one SVG file; each is taken by its name and cut out of sheet metal.

- Shows: SVG paths as sketch curves
- Settings: Size of the whale 0.7 to 1.3; Thickness of the sheet 2 to 8 mm; Where the wind comes from 0 to 360 deg; Letters for the quarters on or off
- Calls: `echoes_kernel::cut` `echoes_kernel::file::svg` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::sphere` `echoes_kernel::turn`

**[Electric guitar body](src/sketch_curves/import_svg/guitar.rs)** (`import_svg_guitar`). The plan of a guitar as a drawing program saves it: one layer with the outline of the body, one with the pockets that a router takes out, one with the holes that go through, one with the neck. Every layer is read by its name and gets its own depth.

- Shows: SVG paths as sketch curves
- Settings: Pickups 1 to 3; Thickness of the body 34 to 50 mm; Depth of the pockets 12 to 24 mm; Neck, pickups and strings on or off
- Calls: `echoes_kernel::cut` `echoes_kernel::file::svg` `echoes_kernel::measure`

**[Cast trivet with leaves](src/sketch_curves/import_svg/trivet.rs)** (`import_svg_trivet`). A stand for hot pots, cast from an ornament. The SVG file draws one leaf and one berry and uses them again and again, each time turned a little further. A leaf with its opening is one path under the even-odd rule.

- Shows: SVG paths as sketch curves
- Settings: Leaves 5 to 10; Width of the drawing 160 to 240 mm; Height of the casting 6 to 14 mm
- Calls: `echoes_kernel::file::svg` `echoes_kernel::join` `echoes_kernel::measure`

**[Violin front from a drawing](src/sketch_curves/import_svg/violin.rs)** (`import_svg_violin`). The front of a violin, as a maker would draw it: the outline in splines and arcs, two f shaped sound holes, the groove of the edge inlay, and the footprints of neck, fingerboard, tailpiece and bridge. The design writes these curves into a DXF file, reads it back and makes the instrument from the layers.

- Shows: DXF lines, arcs, polylines, splines as sketch curves
- Settings: Length of the body 200 to 356 mm; Thickness of the front 4 to 7 mm; Depth of the inlay groove 0.6 to 2 mm; Neck, fingerboard, tailpiece and bridge on or off
- Calls: `echoes_kernel::cut` `echoes_kernel::measure`

**[Pipe flanges from an inch drawing](src/sketch_curves/import_svg/flange.rs)** (`import_svg_flange`). Two flanges, a gasket, bolts and the foot plate of an upright pipe. The draughtsman worked in inches, drew the bolt hole once and placed it around the circle, and placed the anchor slot in rows and columns. The reader turns all of it into millimetres.

- Shows: DXF lines, arcs, polylines, splines as sketch curves
- Settings: Bolts around the flange 4 to 8; Diameter of the flange in the drawing (times 25.4) 146 to 178 mm; Rows of anchor slots 2 to 3; Parts moved apart 0 to 55 mm
- Calls: `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved`

**[Pepper mill from half outlines](src/sketch_curves/import_svg/mill.rs)** (`import_svg_mill`). A turned pepper mill: wooden body and cap, brass ring and knob, steel shaft and grinder. A turner needs only one side of each part, so the drawing holds half outlines of splines, ellipse pieces, arcs and lines. Some lines stop short of the next curve; the reader closes these gaps before the parts are turned.

- Shows: DXF lines, arcs, polylines, splines as sketch curves
- Settings: Radius of the waist in the drawing 16 to 23 mm; Gaps that the drawing leaves 0 to 0.6 mm; Height of the mill 160 to 240 mm; Cut a quarter open on or off
- Calls: `echoes_kernel::measure` `echoes_kernel::solid::revolve`

## Sketch: changing curves

### Round a corner of a sketch (`sketch_fillet`)

Rounds the corner of two curves of a sketch with an arc of a chosen radius. Both curves are trimmed back to the arc, or go on until they meet it.

- Built: line and line; line and arc, arc and arc; beside ellipses and splines

**[Phone stand with soft edges](src/sketch_changes/sketch_fillet/phone_stand.rs)** (`sketch_fillet_phone_stand`). A stand for a small phone on a desk. Its side view was drawn with straight lines only, and every corner was then rounded in the sketch: small ones where a finger touches, a large one behind the phone to make the bend strong.

- Shows: line and line
- Settings: Radius of the small corners 1 to 4 mm; Radius of the bend behind the phone 4 to 22 mm; Width of the stand 45 to 90 mm; Show the phone in the stand on or off
- Calls: `echoes_kernel::sketch::shapes::outline`

**[Gasket of a water pump](src/sketch_changes/sketch_fillet/pump_gasket.rs)** (`sketch_fillet_pump_gasket`). The gasket between a pump and its cover. It was drawn as a large round middle, three small ears for the screws and a straight tab with a fourth hole. Rounding every corner where they meet gives one smooth outline, so that the sheet does not tear and no tool has to reach into a sharp notch.

- Shows: line and arc, arc and arc; line and line
- Settings: Radius of the notches 2 to 10 mm; Distance of the ears from the middle 33 to 39 mm; Radius at the end of the tab 2 to 9 mm; Radius of the opening 14 to 22 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::sketch::shapes::arc_by_centre` `echoes_kernel::sketch::shapes::circle as whole` `echoes_kernel::sketch::shapes::line`

**[Cheese board with a waisted handle](src/sketch_changes/sketch_fillet/serving_board.rs)** (`sketch_fillet_serving_board`). A wooden board for cheese with a handle. The body is an ellipse and the two sides of the handle are smooth curves through a few points. Where they cross, the sharp notch would splinter, so it is rounded; the two corners at the end of the handle are rounded too.

- Shows: beside ellipses and splines
- Settings: Radius where the handle meets the oval 6 to 26 mm; Radius at the end of the handle 2 to 9 mm; Half width in the middle of the handle 8 to 14 mm; Length of the handle 50 to 75 mm
- Calls: `echoes_kernel::curve` `echoes_kernel::cut` `echoes_kernel::sketch::shapes::ellipse_swept` `echoes_kernel::sketch::shapes::line`

### Bevel a corner of a sketch (`sketch_chamfer`)

Cuts the corner of two curves of a sketch off with a straight line. The line is given by one or two distances from the corner, or by one distance and its angle.

- Built: by one or two distances, by distance and angle

**[Garden table with eight-sided tiles](src/sketch_changes/sketch_chamfer/tiled_table.rs)** (`sketch_chamfer_tiled_table`). A small table for the garden whose top is laid with tiles. Each tile was drawn as a square and its four corners cut with the same distance, which makes eight sides. In the gaps between four tiles sits a small dark stone that stands on its corner.

- Shows: by one or two distances, by distance and angle
- Settings: Distance cut off each corner 3 to 13 mm; Side of a tile before cutting 30 to 42 mm; Tiles from left to right 2 to 5; Tiles from front to back 2 to 4
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::sketch::shapes::outline`

**[Keyed plug and socket](src/sketch_changes/sketch_chamfer/keyed_plug.rs)** (`sketch_chamfer_keyed_plug`). A small power connector. Its face is a rectangle whose two upper corners are cut far along the top and less far down the sides, the two lower ones only a little. So it fits the socket in one way and cannot be turned round.

- Shows: by one or two distances, by distance and angle
- Settings: Cut along the top of the face 5 to 14 mm; Cut down the sides of the face 3 to 10 mm; Cut of the lower corners 1 to 4 mm; Pins in each row 2 to 4
- Calls: `echoes_kernel::cut` `echoes_kernel::sketch::offset_areas` `echoes_kernel::sketch::shapes::outline`

**[Chisel on a sharpening stone](src/sketch_changes/sketch_chamfer/sharpening_chisel.rs)** (`sketch_chamfer_sharpening_chisel`). A wood chisel is ground with its long bevel flat on the stone. In the side view of the thin blade the lower front corner is cut by a distance along the bottom and an angle, the grinding angle. The handle is eight-sided: its square section has all four corners cut with the same distance.

- Shows: by one or two distances, by distance and angle
- Settings: Grinding angle 18 to 32 deg; Thickness of the blade 3.5 to 5 mm; Flat left in front of the edge 0.2 to 1.2; Cut of the corners of the handle section 3 to 7 mm
- Calls: `echoes_kernel::sketch::shapes::outline` `echoes_kernel::solid::extrude`

### Trim, extend and break curves (`sketch_trim`)

Changes the curves of a sketch where they meet others: takes a piece out between its neighbours, lets a curve go on to the next one, breaks it and joins it.

- Built: trim a piece up to its neighbours: all kinds of curves; extend to the next curve or to a point; break at crossings, split at a point; join two curves

**[Hand wheel with curved spokes](src/sketch_changes/sketch_trim/hand_wheel.rs)** (`sketch_trim_hand_wheel`). A wheel to turn a valve or a slide by hand. It was drawn with four whole circles and two smooth curves for every spoke, all running through one another. Trimming takes out every piece that is not part of the outline, up to the neighbours on both sides.

- Shows: trim a piece up to its neighbours: all kinds of curves
- Settings: Spokes 3 to 7; Bend of the spokes 0 to 35 deg; Angle that one spoke fills 14 to 28 deg; Radius of the wheel 50 to 70 mm
- Calls: `echoes_kernel::sketch::edit::trim` `echoes_kernel::sketch::shapes::circle as whole`

**[Ventilation grille with a badge](src/sketch_changes/sketch_trim/vent_grille.rs)** (`sketch_trim_vent_grille`). The front of a small fan. Every slat was drawn as one short stroke and then extended to the next curve in its way, the frame or the round badge. One slat stops at a chosen point, where its lever sits. A strut was drawn right across and broken at every crossing; only its pieces between badge and frame are kept.

- Shows: extend to the next curve or to a point; break at crossings, split at a point
- Settings: Slats 4 to 10; Radius of the badge 12 to 25 mm; Width of the opening 100 to 140 mm; Distance of the lever from the frame 10 to 18 mm
- Calls: `echoes_kernel::sketch::edit::break_up` `echoes_kernel::sketch::edit::extend` `echoes_kernel::sketch::edit::extend_to` `echoes_kernel::sketch::shapes::circle as whole` `echoes_kernel::sketch::shapes::line as stroke` `echoes_kernel::sketch::shapes::outline`

**[Coat rack with wire hooks](src/sketch_changes/sketch_trim/coat_rack.rs)** (`sketch_trim_coat_rack`). Three hooks bent from steel wire, their ends dipped in rubber. The side view of a hook was drawn with a whole circle and two long lines. Trimming leaves the half circle and the lines above it; joining makes one curve of them for the bending machine; splitting it at a point marks where the rubber begins.

- Shows: trim a piece up to its neighbours: all kinds of curves; join two curves; break at crossings, split at a point
- Settings: Radius of the bend 12 to 24 mm; Height of the front leg 8 to 24 mm; Share of the front leg that is dipped 0.2 to 0.9; Hooks on the rack 2 to 4
- Calls: `echoes_kernel::sketch::edit::join` `echoes_kernel::sketch::edit::split` `echoes_kernel::sketch::edit::trim` `echoes_kernel::sketch::shapes::arc_by_centre` `echoes_kernel::sketch::shapes::circle` `echoes_kernel::sketch::shapes::line as stroke` `echoes_kernel::solid::pipe`

### Curves at a distance (`sketch_offset`)

Draws new curves at a distance beside the curves of a sketch: one side or both, with sharp, round or cut corners, and as a closed outline around an open curve.

- Built: closed outline of lines, arcs and circles, sharp corners; open run of lines and arcs; ellipses and splines; where the outline falls apart or nothing is left; where a side vanishes beside an arc, in an open run or opposite another; round corners; to both sides at once; sharp corners; corners that are cut; slot around a curve with flat, round and square ends

**[Fish biscuit cutter and biscuit](src/sketch_changes/sketch_offset/cookie_cutter.rs)** (`sketch_offset_cookie_cutter`). One drawing of a fish, made of two arcs, four lines and a circle for the eye, gives everything here. The thin cutting wall, the wide grip rim and the icing of the biscuit are all curves at a distance from it.

- Shows: closed outline of lines, arcs and circles, sharp corners; round corners; sharp corners; corners that are cut
- Settings: Thickness of the cutting wall 0.5 to 2 mm; Width of the grip rim 2.5 to 6 mm; Bare edge around the icing 1 to 4 mm; Corners of the rim (round, sharp, cut)
- Calls: `echoes_kernel::measure` `echoes_kernel::sketch::offset_with` `echoes_kernel::sketch::shapes::arc` `echoes_kernel::sketch::shapes::circle` `echoes_kernel::sketch::shapes::line`

**[Garden pond model](src/sketch_changes/sketch_offset/garden_pond.rs)** (`sketch_offset_garden_pond`). A small model for a garden plan. The bank of the pond is one smooth closed curve and the island an ellipse. The stone edges and the gravel path are curves at a distance from these two.

- Shows: ellipses and splines; to both sides at once
- Settings: Stone edge outside the water line 1 to 3.5 mm; Stone edge over the water 0.5 to 2.5 mm; Width of the gravel path 3 to 7 mm
- Calls: `echoes_kernel::sketch::offset_both` `echoes_kernel::sketch::offset_with` `echoes_kernel::solid::sphere`

**[Layered model of two hills](src/sketch_changes/sketch_offset/contour_hills.rs)** (`sketch_offset_contour_hills`). A model of two hills, glued from thin boards. One outline is drawn, and every board is that outline moved a step further inside. Where the saddle is narrow the outline falls into two, and in the end nothing is left.

- Shows: where the outline falls apart or nothing is left; where a side vanishes beside an arc, in an open run or opposite another
- Settings: Step inside for each board 2 to 3.5 mm; Boards asked for 3 to 9; Thickness of a board 2 to 4 mm
- Calls: `echoes_kernel::sketch::offset_with` `echoes_kernel::sketch::shapes::arc` `echoes_kernel::sketch::shapes::line`

**[Open-air theatre model](src/sketch_changes/sketch_offset/open_theatre.rs)** (`sketch_offset_open_theatre`). The back wall of this little theatre is drawn as one open run of two straight sides and an arc. Each row of seats is the same run moved one step towards the stage, so the rows stay parallel.

- Shows: open run of lines and arcs; sharp corners
- Settings: Rows in front of the wall 2 to 3; Step from row to row 5 to 6 mm; Depth of a row 3 to 5 mm; Height step of the rows 1 to 3 mm
- Calls: `echoes_kernel::sketch::offset_with` `echoes_kernel::sketch::outline_around` `echoes_kernel::sketch::shapes::arc` `echoes_kernel::sketch::shapes::line`

**[Marble board with three lanes](src/sketch_changes/sketch_offset/marble_lanes.rs)** (`sketch_offset_marble_lanes`). A small wooden game board with three winding lanes for marbles. Each lane is drawn as one smooth curve, and the outline around it at half the width on both sides is the lane. The three lanes end flat, round and square.

- Shows: slot around a curve with flat, round and square ends; to both sides at once
- Settings: Width of a lane 6 to 12 mm; Depth of a lane 2 to 5 mm; How far the lanes wind 1.5 to 6 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::sketch::outline_around` `echoes_kernel::solid::sphere`

### Move, copy, turn and scale curves (`sketch_shift`)

Moves and turns curves of a sketch, or draws copies of them that are moved, turned, mirrored, scaled or stretched.

- Built: turn and shift; copy; scale; mirror

**[Puzzle boat](src/sketch_changes/sketch_shift/tangram_boat.rs)** (`sketch_shift_tangram_boat`). The seven pieces of an old square puzzle make a sailing boat. Each piece is drawn once inside the square. A copy of it is then turned and shifted to its place in the boat, without any change of its size.

- Shows: copy; turn and shift
- Settings: Lean of the boat -15 to 15 deg; Room beside the mast 1 to 4 mm; Thickness of the pieces 2 to 6 mm
- Calls: `echoes_kernel::measure` `echoes_kernel::sketch::shapes::outline`

**[Toy aeroplane](src/sketch_changes/sketch_shift/flyer.rs)** (`sketch_shift_flyer`). Only the right half of this wooden aeroplane is drawn: half the body, one wing and half the tail plane. A mirrored copy gives the other half, and one propeller blade is copied around the nose.

- Shows: copy; mirror; turn and shift
- Settings: Length of one wing 26 to 42 mm; How far the wing tips lie back 0 to 12 mm; Blades of the propeller 2 to 4; Turn of the propeller 0 to 90 deg
- Calls: `echoes_kernel::measure` `echoes_kernel::sketch::shapes::arc` `echoes_kernel::sketch::shapes::line`

**[Fan of colour samples](src/sketch_changes/sketch_shift/sample_fan.rs)** (`sketch_shift_sample_fan`). A painter keeps colour samples on a rivet and fans them out. One card with its hole is drawn once. Every other card is a copy of that drawing, turned around the hole by one step more.

- Shows: copy; turn and shift
- Settings: Cards on the rivet 4 to 9; Angle of the open fan 45 to 150 deg; Length of a card 45 to 75 mm; Width of a card 11 to 18 mm
- Calls: `echoes_kernel::measure` `echoes_kernel::sketch::shapes::arc` `echoes_kernel::sketch::shapes::circle` `echoes_kernel::sketch::shapes::line`

**[Set of heart dishes](src/sketch_changes/sketch_shift/heart_dishes.rs)** (`sketch_shift_heart_dishes`). Three or four dishes for sweets, all from one drawing of a heart. Each smaller dish is a scaled copy of the one before, and the wall of a dish is the gap to a copy a little smaller. The set can also be drawn longer.

- Shows: copy; scale
- Settings: Size of a dish beside the one before 0.65 to 0.85; Stretch along the length 0.8 to 1.3; Dishes 2 to 4; Depth of the largest dish 5 to 12 mm
- Calls: `echoes_kernel::measure` `echoes_kernel::sketch::shapes::arc` `echoes_kernel::sketch::shapes::line`

### Mirror and patterns in a sketch (`sketch_pattern`)

Mirrors curves of a sketch at a line, or repeats them in rows or around a point. The copies stay linked: change the drawn original, and every copy follows.

- Built: mirror of curves at a line, linked; rectangular pattern, linked; circular pattern, linked

**[Spectacles drawn once for both eyes](src/sketch_changes/sketch_pattern/spectacles.rs)** (`sketch_pattern_spectacles`). A spectacle frame. Only the half for one eye was drawn: the edge of the lens and the outline of the rim. Both were mirrored at the middle line. The first draft had round lenses; then only the drawn half was changed, and its mirror image followed, because the two are linked.

- Shows: mirror of curves at a line, linked
- Settings: Half width of a lens 21 to 27 mm; Half height of a lens 13 to 21 mm; How square the lenses are 0 to 1; How far the outer brow is pulled up 0 to 6 mm
- Calls: `echoes_kernel::sketch::edit::mirror` `echoes_kernel::solid::pipe`

**[Pocket calculator](src/sketch_changes/sketch_pattern/calculator.rs)** (`sketch_pattern_calculator`). A calculator whose keypad was drawn with one key. That key was repeated in columns and rows. The first draft was a small square key; then only the drawn key got its real size and round corners, and all the others took them over, because they are linked to it.

- Shows: rectangular pattern, linked
- Settings: Width of a key 8 to 13 mm; Height of a key 8 to 10.5 mm; Radius of the key corners 1 to 3.5 mm; Columns of keys 3 to 5; Rows of keys 3 to 6
- Calls: `echoes_kernel::cut` `echoes_kernel::sketch::edit::pattern_rows`

**[Chain ring with crank and pedal](src/sketch_changes/sketch_pattern/chain_ring.rs)** (`sketch_pattern_chain_ring`). The front sprocket of a bicycle. Only one tooth, one window and one screw hole were drawn and repeated around the middle. The first draft had flat teeth and small windows; then only the drawn originals were changed, and every copy around the ring followed.

- Shows: circular pattern, linked
- Settings: Teeth 18 to 32; Height of a tooth 4 to 8 mm; Windows and screw holes 3 to 6; Width of a window 5 to 12 mm
- Calls: `echoes_kernel::sketch::edit::pattern_around`

### Edges and faces as sketch curves (`sketch_project`)

Takes edges, faces and whole bodies into a sketch: straight onto its plane or along a direction, with the silhouettes of round bodies, as the cut of the plane through them, or as they lie in space. What is drawn from them fits the body exactly.

- Built: the outline of the face on which the sketch lies; project an edge onto the plane: lines, circles level and slanted, ellipses, splines; project a whole face or body, with its silhouette; cut of the sketch plane through a body; take a curve of the body into the sketch as it lies in space

**[Lid for an electronics box](src/sketch_changes/sketch_project/box_lid.rs)** (`sketch_project_box_lid`). A small box for a sensor, with a lid for its display. The sketch of the lid lies on the rim of the box and begins with the outline of that face, screw holes and all. So the lid has its holes exactly over the posts, without a single size being typed twice. Only the window and the buttons are drawn new.

- Shows: the outline of the face on which the sketch lies
- Settings: Width of the box 70 to 110 mm; Depth of the box 48 to 70 mm; Radius of the outer corners 5 to 12 mm; Buttons 1 to 4
- Calls: `echoes_kernel::cut` `echoes_kernel::sketch::shapes::circle as whole` `echoes_kernel::sketch::shapes::rectangle as frame_of`

**[Skateboard with its grip tape](src/sketch_changes/sketch_project/grip_tape.rs)** (`sketch_project_grip_tape`). A small skateboard. The rough tape on top must have exactly the shape of the deck and a hole over every screw. Its sketch lies on the top face of the deck and begins with the outline of that face, so only the stripe and the round window that decorate it are drawn new.

- Shows: the outline of the face on which the sketch lies
- Settings: Length between the rounded ends 130 to 190 mm; Width of the deck 46 to 64 mm; How far the sides curve in 2 to 10 mm; Width of the stripe 6 to 20 mm
- Calls: `echoes_kernel::sketch::shapes::circle as whole` `echoes_kernel::sketch::shapes::outline`

**[Sloping panel of a desk console](src/sketch_changes/sketch_project/console_panel.rs)** (`sketch_project_console_panel`). A desk box with a sloping front, as for a small mixer. The panel that covers the slope is drawn in a sketch on the sloping face itself: the sketch takes the outline of the face, however the slope is tilted, and the holes for knobs and switches are drawn inside it.

- Shows: the outline of the face on which the sketch lies
- Settings: Slope of the front 20 to 45 deg; Width of the console 100 to 160 mm; Length of the slope 70 to 95 mm; Knobs 2 to 5
- Calls: `echoes_kernel::sketch::shapes::circle as whole` `echoes_kernel::sketch::shapes::rectangle as frame_of`

**[Pen stand with a plate above its base](src/sketch_changes/sketch_project/pen_stand.rs)** (`sketch_project_pen_stand`). The base has a sloping top with holes square to it, so the pens lean. The plate above is drawn from the edges of the base. The wavy outline and the four round posts are projected straight up. The rims of the pen holes are projected along the pens: slanted circles become ellipses there, and every pen goes through both parts.

- Shows: project an edge onto the plane: lines, circles level and slanted, ellipses, splines
- Settings: How far the pens lean 12 to 30 deg; Pens 3 to 5; Radius of the pen holes 6.5 to 9 mm; Height of the plate 66 to 90 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::sketch::project_edges` `echoes_kernel::sketch::straight` `echoes_kernel::topology`

**[Foam insert for a tool drawer](src/sketch_changes/sketch_project/tool_drawer.rs)** (`sketch_project_tool_drawer`). A hammer, a screwdriver and a ring spanner float over the foam. Each is projected onto it as a whole body. Round tools have no edge where they end to the side, so their silhouettes are taken as well. The outline of each shadow, a little wider, is cut into the foam as a pocket.

- Shows: project a whole face or body, with its silhouette
- Settings: Room around the tools 0.8 to 3 mm; Depth of the pockets 8 to 20 mm; Length of the hammer 170 to 220 mm; How the spanner lies -6 to 6 deg
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::sketch::offset_areas` `echoes_kernel::sketch::project_body` `echoes_kernel::sketch::project_outline` `echoes_kernel::sketch::straight` `echoes_kernel::solid::revolve` `echoes_kernel::solid::sphere` `echoes_kernel::topology`

**[Ribs of a model wing](src/sketch_changes/sketch_project/wing_ribs.rs)** (`sketch_project_wing_ribs`). The wing is made first, as one full body. Then the plane of each rib cuts it, and the curves of the cut are the sketch of that rib. The same plane also cuts the two tubes that carry the wing, which gives their holes. The outline moves inwards by the thickness of the skin, and only the round hole in the middle is drawn new.

- Shows: cut of the sketch plane through a body
- Settings: Ribs 3 to 6; How far the ribs are turned 0 to 20 deg; Thickness of the skin 1.2 to 2 mm; Length of the wing section at the tip 98 to 135 mm
- Calls: `echoes_kernel::area` `echoes_kernel::cut` `echoes_kernel::sketch::cut_body` `echoes_kernel::sketch::offset_areas` `echoes_kernel::solid::loft` `echoes_kernel::topology`

**[Pipe branch with its weld seam](src/sketch_changes/sketch_project/weld_seam.rs)** (`sketch_project_weld_seam`). A branch pipe meets a main pipe at an angle. The edge between them bends in all directions and lies in no plane. The sketch takes it as it lies in space, without flattening it, and the weld bead is a pipe along that curve.

- Shows: take a curve of the body into the sketch as it lies in space
- Settings: Angle between the pipes 50 to 90 deg; Radius of the branch 20 to 32 mm; Width of the weld bead 6 to 10 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::sketch::include_edges` `echoes_kernel::sketch::paths` `echoes_kernel::solid::pipe` `echoes_kernel::topology`

### Curves of a sketch thrown onto a face (`project_to_surface`)

Takes curves that were drawn flat, or freely in space, and brings them onto the faces of a body: straight in one direction, to the nearest place, or bent around it like paper.

- Built: along a direction; to the nearest point; wrapped around a cylinder or a cone

**[Ladybird with thrown spots](src/sketch_changes/project_to_surface/ladybird.rs)** (`project_to_surface_ladybird`). A toy ladybird of painted wood. The line between the wings, the collar and seven round spots are drawn on a flat card. From there they fall straight down onto the round shell, and black cords lie where they land.

- Shows: along a direction
- Settings: Radius of the spots 2.5 to 5.5 mm; Outer spots, distance from the middle 14 to 21 mm; Thickness of the cords 0.8 to 2 mm; Height of the card 38 to 65 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::intersect` `echoes_kernel::solid::sphere` `echoes_kernel::topology` `echoes_kernel::view::project_on`

**[Lighthouse with wrapped stripes](src/sketch_changes/project_to_surface/lighthouse.rs)** (`project_to_surface_lighthouse`). A model lighthouse. Its red stripes, the frames of its windows and its door are drawn on a flat sheet, the unrolled wall of the tower. Then the sheet is bent around the cone. The waves on the balcony are a straight strip bent around a cylinder. Nothing is stretched, so every line keeps its length.

- Shows: wrapped around a cylinder or a cone
- Settings: Stripes 1 to 4; Turns of each stripe 0.25 to 1.5; Radius of the tower at the top 8 to 12 mm; Waves around the balcony 6 to 16
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::solid::cone` `echoes_kernel::solid::sphere` `echoes_kernel::topology` `echoes_kernel::view::wrap_on`

**[Pendant wound with wire](src/sketch_changes/project_to_surface/pendant.rs)** (`project_to_surface_pendant`). A clear stone, shaped like a lens, held by a golden wire. The wire is first drawn as a loose spiral that floats around the stone. Then each of its points goes to the nearest place of the stone, and so the wire follows both round faces and goes over the sharp rim.

- Shows: to the nearest point
- Settings: Turns of the wire 1 to 4; How loose the spiral is 5 to 12 mm; Thickness of the wire 1 to 2 mm; Thickness of the stone 18 to 28 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::intersect` `echoes_kernel::solid::sphere` `echoes_kernel::solid::torus` `echoes_kernel::topology` `echoes_kernel::view::project_on`

### Outline of a body turned around an axis (`spun_profile`)

The largest outline of a body that turns around an axis: at every height the greatest distance from it. Turned back around the axis it is the smallest blank for a lathe, or the room that a turning part needs.

- Built: largest outline of a turned body, for lathes

**[Crankshaft and its blank](src/sketch_changes/spun_profile/crankshaft.rs)** (`spun_profile_crankshaft`). A two-throw crankshaft with counterweights. Before a lathe can start, one has to know how thick the blank has to be at every place along the shaft: that is the largest outline of the finished part turned around its main axis. The clear body is the blank with the allowance that is machined off, open by a quarter.

- Shows: largest outline of a turned body, for lathes
- Settings: Distance of the crank pins from the axis 18 to 32 mm; Radius of the counterweights 32 to 48 mm; Diameter of the crank pins 16 to 26 mm; Allowance of the blank 0.5 to 3 mm
- Calls: `echoes_kernel::join` `echoes_kernel::measure`

**[Turbine runner in its ring](src/sketch_changes/spun_profile/stirrer.rs)** (`spun_profile_stirrer`). The runner of a small water turbine turns inside a ring that guides the water. The ring has to come as close to the tilted blades as it can without touching them. Its bore is the largest outline of the turning runner, moved outwards by the gap: the tips of the blades are ground round, so the outline is an arc.

- Shows: largest outline of a turned body, for lathes
- Settings: Blades 3 to 6; Pitch of the blades 20 to 60 deg; Gap between blade and ring 1 to 5 mm; Radius of the blade tips 42 to 60 mm
- Calls: `echoes_kernel::common` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::revolve` `echoes_kernel::solid::sphere` `echoes_kernel::turn`

**[Room of a robot arm](src/sketch_changes/spun_profile/robot_room.rs)** (`spun_profile_robot_room`). A robot arm turns all the way round on its base. A guard around it has to keep clear of every place that any part of it can reach: that room is the largest outline of the arm, turned around the base axis. The upper arm and the forearm are at a slant, so their outlines are curved.

- Shows: largest outline of a turned body, for lathes
- Settings: Upper arm from the vertical 10 to 70 deg; Forearm from the vertical 60 to 140 deg; Length of the forearm 60 to 110 mm
- Calls: `echoes_kernel::join`

### Find constraints by itself (`sketch_auto`)

Takes a sketch that was drawn a little inaccurately and proposes constraints and dimensions with round numbers, until nothing in it is free.

- Built: proposes constraints and dimensions that fix a drawn sketch

**[Strike plate of a door lock](src/sketch_changes/sketch_auto/strike_plate.rs)** (`sketch_auto_strike_plate`). The steel plate in a door frame that the latch and the bolt snap into. Its outline with two openings and two screw holes is drawn by hand; the kernel finds the rules and sizes that make it exact, and the same sketch then shapes the plate, the openings in the wood and the screw holes.

- Shows: proposes constraints and dimensions that fix a drawn sketch
- Settings: Length of the plate 70 to 84 mm; Length of each opening 11 to 15 mm; How far the drawing is off 0.02 to 0.08 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::hole::hole` `echoes_kernel::join` `echoes_kernel::solid::cone` `echoes_kernel::topology`

**[Bell crank with two push rods](src/sketch_changes/sketch_auto/bell_crank.rs)** (`sketch_auto_bell_crank`). A three-eyed lever on a pivot: the pull of one rod comes out of the other at a right angle. Its outline of three arcs, three straight flanks and three bores is drawn by hand; the kernel finds that the flanks touch the eyes, that the bores share their centres and which round sizes are meant.

- Shows: proposes constraints and dimensions that fix a drawn sketch
- Settings: Arm to the first rod 38 to 60 mm; Arm to the second rod 30 to 46 mm; How far the drawing is off 0.02 to 0.08 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join`

**[Sliding motor plate with slots](src/sketch_changes/sketch_auto/motor_mount.rs)** (`sketch_auto_motor_mount`). A motor hangs under this plate, and the plate slides on two rails to tension the belt. Its sketch has four slots, a bore and four screw holes. It is drawn by hand; the kernel finds the level lines, the arcs that close the slots smoothly, the equal radii and the round sizes.

- Shows: proposes constraints and dimensions that fix a drawn sketch
- Settings: Travel of the slots 4 to 10 mm; Spacing of the motor screws 30 to 33 mm; How far the drawing is off 0.02 to 0.07 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join`

## Sketch: rules and dimensions

### Rules between curves (`constraints`)

Holds curves to one another by rules: ends meet, lines stay level, circles touch, one side mirrors the other, copies keep step. The solver moves a rough drawing until every rule holds.

- Built: coincident; collinear; concentric; equal; horizontal, vertical; points level or upright to each other; middle of a line; parallel, perpendicular; tangent: line, circle, arc; tangent: a spline at its end; smooth (same bend) between splines; symmetric to a line; polygon; offset, one or two sides; rectangular and circular pattern; fixed in place; a point on a spline; a circle tangent to an ellipse or a spline between its ends; to a face: point on a face, line on a plane, line parallel to a plane, square to a face; a line tangent to an ellipse or a spline; middle of a line, an arc, a piece of an ellipse or a spline; smooth: equal curvature; symmetric: splines and ellipses; symmetric: an outline with a hole; same length of any two curves; points at one distance from a curve; perpendicular to an ellipse or a spline; parallel, perpendicular, horizontal, vertical, collinear; concentric, with a gap; turned copy; row of copies; grid of copies; ring of copies; offset of lines and arcs

**[Belt drive with idler](src/sketch_rules/constraints/belt_drive.rs)** (`constraints_belt_drive`). A small motor pulley drives a large one by a flat belt, and an idler below the middle of the lower run keeps it tight. The belt is not drawn to size: rules make its straight runs touch the pulleys, offset its back by the thickness and put the idler where it belongs.

- Shows: concentric; equal; points level or upright to each other; middle of a line; tangent: line, circle, arc; offset, one or two sides; fixed in place; offset of lines and arcs
- Settings: Radius of the motor pulley 10 to 18 mm; Radius of the driven pulley 22 to 30 mm; Distance between the shafts 70 to 100 mm; Thickness of the belt 2 to 4 mm
- Calls: `echoes_kernel::curve`

**[Butterfly brooch](src/sketch_rules/constraints/butterfly.rs)** (`constraints_butterfly`). A butterfly for a wall or a coat. Only its right half is drawn with care; the left one is a rough copy. Rules mirror splines, ellipses and the outline with its hole, keep the wing edge smooth and put the white dots at one distance from the edge of the lower wing.

- Shows: symmetric to a line; symmetric: splines and ellipses; symmetric: an outline with a hole; smooth (same bend) between splines; smooth: equal curvature; a point on a spline; points at one distance from a curve; tangent: a spline at its end; middle of a line, an arc, a piece of an ellipse or a spline
- Settings: Reach of the upper wing 34 to 46 mm; Length of the eye spots 6 to 10 mm; How far the dots lie from the edge 2.5 to 4 mm; Slope of the feelers where they start 45 to 80 deg
- Calls: 

**[Test tube rack](src/sketch_rules/constraints/tube_rack.rs)** (`constraints_tube_rack`). A rack for test tubes with pegs for drying them and a round station for a beaker and its stirring rods. The plate is drawn crooked and only the first of each kind of hole is given a place: rows, a grid and a ring of copies put the others where they belong, and the edges are made square and level.

- Shows: parallel, perpendicular; parallel, perpendicular, horizontal, vertical, collinear; horizontal, vertical; collinear; middle of a line; points level or upright to each other; row of copies; grid of copies; ring of copies; rectangular and circular pattern
- Settings: Tubes side by side 3 to 5; Rows of tubes 2 to 3; Distance from tube to tube 20 to 26 mm; Radius of a tube hole 6 to 8.5 mm
- Calls: 

**[Round stone window](src/sketch_rules/constraints/rose_window.rs)** (`constraints_rose_window`). A small round window with a stone rim, stone spokes from a many-cornered hub and a round coloured pane between each two spokes. Only one spoke and one pane are drawn; the other spokes are turned copies of the first, and the panes are a ring of copies.

- Shows: polygon; turned copy; ring of copies; concentric; concentric, with a gap; offset, one or two sides; offset of lines and arcs; points level or upright to each other
- Settings: Panes around the hub 5 to 8; Radius of the window 55 to 70 mm; Width of the stone rim 7 to 10 mm; Width of a spoke 3 to 5 mm; Size of the panes 0.6 to 0.95
- Calls: 

**[Oval cam with followers](src/sketch_rules/constraints/cam_followers.rs)** (`constraints_cam_followers`). An oval cam on a shaft moves three followers: a flat tappet on top, a roller at the side and a pointed pin that always stands square on the cam. A brass tape below is as long as the way around the cam. Every one of these is a rule in the sketch.

- Shows: a line tangent to an ellipse or a spline; a circle tangent to an ellipse or a spline between its ends; perpendicular to an ellipse or a spline; same length of any two curves; coincident; horizontal, vertical; fixed in place; points level or upright to each other
- Settings: Angle of the cam 25 to 155 deg; Long radius of the cam 17 to 23 mm; Short radius of the cam 11 to 15 mm; Radius of the roller 5 to 8 mm
- Calls: `echoes_kernel::solid::cone`

**[Rib of a chute frame](src/sketch_rules/constraints/chute_rib.rs)** (`constraints_chute_rib`). A stiffening rib between a wall and a sloping roof plate that rests on a round rail, above a sloping floor. Its profile is drawn on a plane through all four: the traces of their faces come into the sketch as fixed curves, and rules hold the corners and edges to them.

- Shows: to a face: point on a face, line on a plane, line parallel to a plane, square to a face
- Settings: Fall of the roof plate 10 to 30 deg; Slope of the floor -8 to 10 deg; Distance of the rail from the wall 62 to 80 mm; Length of the rib along the roof 60 to 95 mm
- Calls: `echoes_kernel::sketch::face_trace` `echoes_kernel::topology`

### Dimensions in a sketch (`dimensions`)

Gives the curves of a drawing their sizes: distances, angles, radii, lengths and more. The solver moves the rough drawing until every size is right; a size that is only measured holds nothing and is read back.

- Built: distance: along, horizontal, vertical; distance from a line; angle; radius, diameter; the two radii of an ellipse; gap between circles, distance to a tangent, diameter across an axis, distance of an offset; only measuring (driven); from a point or a line to a face; length of any curve; shortest distance to a curve; longest distance to a curve; distance along any direction; angle at a corner; diameter across an axis

**[Turned candle holder](src/sketch_rules/dimensions/candle_holder.rs)** (`dimensions_candle_holder`). A candle holder turned from wood. Its half outline is drawn by eye and then sized by the diameters across the axis, by heights and by the two slopes. The total height and the length of the foot's slope are only measured, and the solver reads them back.

- Shows: distance: along, horizontal, vertical; angle; diameter across an axis; only measuring (driven)
- Settings: Diameter of the foot 50 to 70 mm; Diameter of the stem 12 to 20 mm; Diameter of the cup 32 to 44 mm; Slope of the foot 15 to 42 deg; Length of the stem 20 to 40 mm
- Calls: `echoes_kernel::solid::cone` `echoes_kernel::solid::revolve`

**[Porthole with hinge](src/sketch_rules/dimensions/porthole.rs)** (`dimensions_porthole`). A porthole for a boat: a brass ring with a glass in it, eight bolts and a hinge. The circles are drawn apart and crooked; the dimensions give the window, the width of the ring, the seat of the glass and how far the hinge edge lies from the far side of the rim.

- Shows: radius, diameter; gap between circles, distance to a tangent, diameter across an axis, distance of an offset
- Settings: Diameter of the window 50 to 80 mm; Width of the brass ring 16 to 22 mm; How far the glass reaches under the ring 2 to 5 mm; Length of the hinge lug 8 to 20 mm; Distance between the hinge screws 20 to 36 mm
- Calls: 

**[Oval mirror](src/sketch_rules/dimensions/oval_mirror.rs)** (`dimensions_oval_mirror`). An oval mirror in a wooden frame. The brass strip around the glass is bought by the metre, so its length is a dimension, and the solver finds the radius of the oval that makes it fit. The hook is placed by its shortest way to the glass.

- Shows: the two radii of an ellipse; length of any curve; shortest distance to a curve; longest distance to a curve; only measuring (driven)
- Settings: Width of the glass 50 to 76 mm; Length of the brass strip 270 to 330 mm; Shortest way from the hook to the glass 20 to 30 mm; Width of the wooden frame 8 to 14 mm
- Calls: 

**[Garden sundial](src/sketch_rules/dimensions/sundial.rs)** (`dimensions_sundial`). A sundial on a stone column. The hour lines stand at angles that depend on where on earth it stands, and each is a dimension at the corner under the pointer. The pointer itself is sized along its own slope and by its angle to the dial.

- Shows: angle; angle at a corner; distance along any direction; distance from a line
- Settings: Latitude of the place 25 to 65 deg; Length of the hour lines 42 to 55 mm; Length of the pointer's edge 28 to 40 mm
- Calls: 

**[Cooling channel in a mould](src/sketch_rules/dimensions/mould_cooling.rs)** (`dimensions_mould_cooling`). An insert of an injection mould. Its cooling channel and the bore of a temperature sensor are drawn on a level plane and sized from the sloping wall of the cavity itself: a line and a point, each at its true distance from that face, measured square to it.

- Shows: from a point or a line to a face
- Settings: Angle of the cavity wall 45 to 75 deg; Steel between channel and cavity 4 to 10 mm; Diameter of the channel 6 to 10 mm; Height of the plane of the drawing 30 to 42 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::sketch::face_trace` `echoes_kernel::topology`

### Solving (`sketch_solve`)

Takes a rough drawing and rules for it, and moves the points as little as possible until all rules hold. It also says what can still move, what is said twice and what contradicts.

- Built: points move as little as possible until all rules hold; says what is free, said twice or contradictory

**[Linkage with a pen](src/sketch_rules/sketch_solve/four_bar.rs)** (`sketch_solve_four_bar`). A short crank turns all the way round and swings a rocker through a plate that carries a pen. Only the lengths of the bars and the angle of the crank are given to the solver, and it finds every joint from a rough drawing. The dots are the loop that the pen draws.

- Shows: points move as little as possible until all rules hold; says what is free, said twice or contradictory
- Settings: Angle of the crank 20 to 160 deg; Length of the crank 16 to 22 mm; Length of the plate between its joints 50 to 60 mm; Length of the rocker 36 to 46 mm
- Calls: 

**[Scissor lift](src/sketch_rules/sketch_solve/scissor_lift.rs)** (`sketch_solve_scissor_lift`). Two scissor frames carry a platform. The rules say that all arms are equally long and cross at their middles, but they do not say how high the lift is. The solver reports the one direction that is free and what is said twice, and it moves the rough drawing as little as possible.

- Shows: points move as little as possible until all rules hold; says what is free, said twice or contradictory
- Settings: Crosses above each other 1 to 3; Length of an arm 40 to 50 mm; Height of one cross 16 to 34 mm; The drawing gives the height on or off; The drawing says that the platform is level on or off
- Calls: 

**[Roof truss](src/sketch_rules/sketch_solve/roof_truss.rs)** (`sketch_solve_roof_truss`). The drawing of a roof truss gives the span, the pitch of the roof and where the posts stand. It also writes the height of the middle post on it, which follows already from the rest. When the written height is wrong, the solver names the contradiction and leaves the drawing as it was.

- Shows: points move as little as possible until all rules hold; says what is free, said twice or contradictory
- Settings: Span between the walls 110 to 160 mm; Pitch of the roof 22 to 45 deg; What the drawing also says (a height that is 9 mm too much, the right height once more, nothing more)
- Calls: 

## Flat areas

### Areas between curves (profiles) (`areas`)

Finds every flat area that the curves of a sketch enclose. Where curves cross, each part is an area of its own, and areas can be taken one by one or several as one.

- Built: lines; arcs and circles; ellipses; splines; holes in areas; several areas as one; curves beside the plane of the sketch; the outline of a flat face as an area

**[Stained glass window](src/flat_areas/areas/stained_glass.rs)** (`areas_stained_glass`). A church window with a sun over hills and a river. The sketch is only a frame, two circles, some rays and some waves that cross each other as they like. Every area between them becomes a pane of glass, and what is left between the panes is the lead that holds them.

- Shows: lines; arcs and circles; splines; holes in areas
- Settings: Rays of the sun 5 to 17; Radius of the sun 38 to 64 mm; Width of the lead 3 to 7 mm; Panes in front of the lead 0 to 60 mm
- Calls: `echoes_kernel::sketch::areas` `echoes_kernel::sketch::areas_together` `echoes_kernel::sketch::offset_areas` `echoes_kernel::sketch::shapes`

**[House from its floor plan](src/flat_areas/areas/floor_plan.rs)** (`areas_floor_plan`). A model of a house, 1:50. The plan is one sketch: the outline of the house, the outline of every room, and two short lines across a wall for each door and window. The areas between them are the floors, the walls and the openings. Walls are taken as one body, the ground plate is all areas as one.

- Shows: lines; arcs and circles; ellipses; holes in areas; several areas as one
- Settings: Height of the walls 24 to 56 mm; Width of the doors 14 to 21 mm; Half the length of the court 24 to 42 mm; Radius of the round bay 24 to 44 mm
- Calls: `echoes_kernel::join` `echoes_kernel::sketch::areas` `echoes_kernel::sketch::areas_together` `echoes_kernel::sketch::shapes` `echoes_kernel::solid::sphere`

**[Pump with a slanted cover](src/flat_areas/areas/pump_gasket.rs)** (`areas_pump_gasket`). A pump housing whose top is cut off at an angle. Nobody has to draw the gasket and the cover: the flat top face gives its own outline as an area, with the chamber and the screw holes as holes in it. Round walls that are cut at an angle give ellipses, and the gasket has exactly these.

- Shows: the outline of a flat face as an area; ellipses; arcs and circles; lines; holes in areas
- Settings: Slant of the top 0 to 30 deg; Radius of the chamber 21 to 31 mm; Diameter of the screw holes 4 to 8 mm; Distance between the parts 0 to 50 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::moved` `echoes_kernel::sketch::area_of_face` `echoes_kernel::topology`

**[Lantern drawn in space](src/flat_areas/areas/lantern.rs)** (`areas_lantern`). The sketch is only a cage of straight lines in space, as one would bend it from wire. The operation finds each plane that holds a closed loop of these lines and gives the areas in it, with their place. So every leaning side becomes a pane of glass and every slope of the roof a sheet of copper.

- Shows: curves beside the plane of the sketch; lines
- Settings: Sides 4 to 9; Radius at the foot 24 to 50 mm; Radius below the roof 34 to 64 mm; Height of the roof 16 to 60 mm; Panes off the frame 0 to 30 mm
- Calls: `echoes_kernel::join` `echoes_kernel::sketch::areas` `echoes_kernel::sketch::offset_areas` `echoes_kernel::sketch::shapes` `echoes_kernel::solid::sphere` `echoes_kernel::solid::torus`

### Join, cut and intersect flat areas (`area_boolean`)

Makes new flat areas from closed outlines: everything they cover together, what one group covers and another does not, or what both cover. The outlines may be made of lines, arcs, ellipses and splines and may cross as they like.

- Built: outlines of lines, arcs, ellipses, splines

**[Door key with its lock plate](src/flat_areas/area_boolean/door_key.rs)** (`area_boolean_door_key`). An old iron key and the brass plate of its lock. Nobody has to trace either outline: the key is circles, an ellipse and rectangles that are joined, with the ornament and the wards cut out of it. The rounded corners of the bit and the shield shape of the plate are what two shapes have in common.

- Shows: outlines of lines, arcs, ellipses, splines
- Settings: Length of the bit 16 to 30 mm; Depth of the ward slots 3 to 13 mm; Size of the bow ornament 8 to 13 mm; Thickness of the key 4 to 9 mm
- Calls: `echoes_kernel::area::common` `echoes_kernel::area::cut` `echoes_kernel::area::join`

**[Jigsaw puzzle with a landscape](src/flat_areas/area_boolean/jigsaw.rs)** (`area_boolean_jigsaw`). A puzzle of a lake between hills under the sun. A piece is its rectangle with the knobs it owns joined to it and the knobs of its neighbours cut out. Its colours are what it has in common with the sun, the hills and the lake, so the picture fits across all pieces.

- Shows: outlines of lines, arcs, ellipses, splines
- Settings: Pieces across 3 to 5; Pieces high 2 to 4; Size of the knobs 20 to 32 mm; Distance between the pieces 0.5 to 14 mm
- Calls: `echoes_kernel::area::common` `echoes_kernel::area::cut` `echoes_kernel::area::join`

**[Head gasket of an engine](src/flat_areas/area_boolean/head_gasket.rs)** (`area_boolean_head_gasket`). The sheet between an engine block and its head. Its outline is a rounded rectangle joined with a lobe for every screw. The curved water passages are what a ring around a bore has in common with a few wedges, and all openings are cut out in one go.

- Shows: outlines of lines, arcs, ellipses, splines
- Settings: Cylinders 2 to 6; Radius of the bores 20 to 28 mm; Angle of each water passage 20 to 46 deg; Height of the gasket above the block 1 to 70 mm
- Calls: `echoes_kernel::area::common` `echoes_kernel::area::cut` `echoes_kernel::area::join`

### Grow and shrink flat areas (`area_offset`)

Moves the border of flat areas outwards or inwards by a distance. Holes shrink or grow the other way, and an area may fall into pieces or vanish. At corners the new border can stay sharp, go round or be bevelled.

- Built: sharp, round and bevelled corners; areas that split or vanish; holes

**[Cookie cutters with sharp, round and bevelled rims](src/flat_areas/area_offset/cookie_cutters.rs)** (`area_offset_cookie_cutters`). Each cutter is drawn once, as the outline of its cookie. The blade is that shape grown by the thickness of the metal, without the shape itself, and the grip on top is grown further. The icing on each cookie is the shape shrunk inwards.

- Shows: sharp, round and bevelled corners; areas that split or vanish; holes
- Settings: Width of the grip 3 to 7 mm; Thickness of the metal 0.5 to 2.5 mm; Icing inside the cookie's edge 1.5 to 11 mm; Cutters above their cookies 0 to 40 mm
- Calls: `echoes_kernel::area::area_of` `echoes_kernel::area::cut`

**[Terraced island with a crater lake](src/flat_areas/area_offset/island.rs)** (`area_offset_island`). A landscape model cut from plates. Only the coast and the lake are drawn. Every level is the island shrunk by one more step, so the lake grows from level to level, the narrow waist gives way, the island falls into two hills and at last the hills vanish.

- Shows: sharp, round and bevelled corners; areas that split or vanish; holes
- Settings: Each level further in 3 to 8 mm; Levels 3 to 9; Thickness of a level 3 to 9 mm; Radius of the lake 4 to 20 mm
- Calls: 

**[Loudspeaker with a perforated grille](src/flat_areas/area_offset/speaker.rs)** (`area_offset_speaker`). A small loudspeaker cabinet. The front plate is drawn with round holes that are larger in the middle, and then shrunk, which grows every hole by the same distance. Where the holes meet, the webs break and small three-cornered pieces of plate come loose.

- Shows: sharp, round and bevelled corners; areas that split or vanish; holes
- Settings: Growth of the holes 0 to 2.5 mm; Radius of the middle hole as drawn 7 to 9 mm; Loose pieces in front of the grille 0 to 70 mm
- Calls: `echoes_kernel::solid::cone` `echoes_kernel::solid::sphere`

### Convex hull and Minkowski sum of flat areas (`area_hull`)

Makes the smallest convex area around curves and points, and the sum of two areas: every point of one moved by every point of the other. Arcs stay arcs, the straight pieces touch them tangentially, and holes stay where the other area does not fill them.

- Built: convex hull of areas; Minkowski sum of two areas

**[Belt drive with three pulleys](src/flat_areas/area_hull/belt_drive.rs)** (`area_hull_belt_drive`). A motor pulley, a large wheel and an idler on one plate. The belt follows the convex hull of the three circles: straight where it is free, round where it lies on a pulley. The belt has a thickness, which is the sum of that outline and a small disc, and the plate is the hull of the bearing bosses.

- Shows: convex hull of areas; Minkowski sum of two areas
- Settings: Radius of the large wheel 30 to 55 mm; Radius of the motor pulley 12 to 26 mm; Height of the idler over the middle 45 to 90 mm; Thickness of the belt 1.5 to 5 mm
- Calls: `echoes_kernel::area`

**[Gear pump with its gasket](src/flat_areas/area_hull/gear_pump.rs)** (`area_hull_gear_pump`). Two gears turn in two bores that overlap. The outline of the housing is the hull of the round bosses around the six screws, and the gasket seals a margin around both bores: the two bores and a disc added give its inner edge.

- Shows: convex hull of areas; Minkowski sum of two areas
- Settings: Radius of the bores 20 to 28 mm; Distance of the two shafts 32 to 46 mm; Margin around the bores 1.5 to 6 mm; Cover lifted 0 to 60 mm
- Calls: `echoes_kernel::area`

**[Where a robot foot can stand](src/flat_areas/area_hull/keep_out.rs)** (`area_hull_keep_out`). A work table with a vise, two posts, an angle bracket and a ring. The centre of the foot may not come closer to any of them than the foot reaches: each fixture plus the outline of the foot is its keep-out area. What the table has left is the area in which the foot can be set down.

- Shows: Minkowski sum of two areas; convex hull of areas
- Settings: Width of the foot 16 to 56 mm; Round foot on or off; Gap between the two posts 20 to 80 mm
- Calls: `echoes_kernel::area`

### Middle line of an area (`medial_axis`)

Finds the middle line of a flat area: all places that are equally far from two sides, around holes too. For an outline of straight lines it also gives the roof that rises equally steeply from every side.

- Built: all places equally far from two sides (medial axis), straight roof over an outline

**[House with a hip roof](src/flat_areas/medial_axis/house_roof.rs)** (`medial_axis_house_roof`). An architect's model of a house with a plan shaped like an L, a T or a ring around a court. Nobody has to construct the roof: from the outline of the eaves the operation gives every hip, valley and ridge. In front lies the plan, with the roof lines in black and the middle line of the same outline in orange.

- Shows: all places equally far from two sides (medial axis), straight roof over an outline
- Settings: Shape of the plan (L shaped, T shaped, Around a court); Width of the wings 40 to 58 mm; Slope of the roof 20 to 55 deg; Eaves beyond the walls 1 to 10 mm
- Calls: `echoes_kernel::area::cut` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::sketch::medial_axis` `echoes_kernel::sketch::offset_areas` `echoes_kernel::sketch::roof` `echoes_kernel::surface::sew`

**[Maple leaf with its veins](src/flat_areas/medial_axis/maple_leaf.rs)** (`medial_axis_maple_leaf`). A leaf cut from a plate. Only its jagged outline is drawn. Its veins are the middle line of this outline: they run into every point of the leaf by themselves, thickest where the leaf is widest.

- Shows: all places equally far from two sides (medial axis), straight roof over an outline
- Settings: Depth of the bays between the lobes 0 to 1; Width of the leaf 0.8 to 1.25; Thickness of the veins 0.5 to 1.6; Touching circles shown 0 to 5
- Calls: `echoes_kernel::area` `echoes_kernel::moved` `echoes_kernel::sketch::medial_axis` `echoes_kernel::solid::torus`

**[Cooling plate with a water channel](src/flat_areas/medial_axis/cold_plate.rs)** (`medial_axis_cold_plate`). A plate under power electronics, with openings for screws and plugs. The water has to stay well away from each opening and from the edge. So the channel is milled along the middle line of the plate: the rounds of it, without the dead ends, and a way in and out.

- Shows: all places equally far from two sides (medial axis), straight roof over an outline
- Settings: Radius of the round openings 10 to 19 mm; Width of the channel 4 to 9 mm; Half length of the plug slot 12 to 30 mm; Height of the cover above the plate 2 to 100 mm
- Calls: `echoes_kernel::area::cut` `echoes_kernel::area::join` `echoes_kernel::curve` `echoes_kernel::sketch::areas` `echoes_kernel::sketch::medial_axis` `echoes_kernel::sketch::outline_around` `echoes_kernel::solid::cone`

## Making solids

### Extrude (`extrude`)

Pushes a flat outline along a direction and makes a body of it: to a distance, up to a face or another body, straight or with leaning sides.

- Built: to one side; to two sides, or symmetric; from a plane beside the sketch; outline of lines; outline with arcs or circles; outline with an ellipse; outline with splines; letters; several areas at once; of a face of a body; up to a flat face or plane, through everything; with a taper: lines; with a taper: arcs and circles; open outline, gives a surface; with a taper: ellipses and splines; with a taper: sides that vanish beside an arc or meet before the end, an arc that grows beyond a circle; open outline with a taper; up to a curved face or a chain of faces, with a distance beyond it; up to the next body; thin walls along an outline, open or closed, to one or both sides; a different taper for single sides; along any direction, from a plane beside the outline, one or two sides, symmetric; several areas with holes in one step, areas that touch; open or closed outline as a surface, up to a face or a chain of faces; with twist, scale and steps

**[Corner of a machine frame](src/solids/extrude/machine_frame.rs)** (`extrude_machine_frame`). Rails with slots for screws, as machines and work benches are built from. All four parts are the same outline, pushed to another length. The two rails on the floor stop at the plane of their mitre, and the brace is pushed from its middle to both sides until it meets the rail below and the post.

- Shows: to one side; to two sides, or symmetric; outline of lines; outline with arcs or circles; up to a flat face or plane, through everything
- Settings: Angle of the corner 60 to 130 deg; Slope of the brace 40 to 60 deg; Width of the slots 5 to 12 mm; Height of the post 180 to 300 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::solid::extrusion`

**[Sand castle and its mould](src/solids/extrude/sandcastle.rs)** (`extrude_sandcastle`). A castle for the beach, and the mould that is lifted off it. Every wall is an outline pushed up while its sides lean inwards, so nothing holds the sand back. The roofs are the same step with sides that lean so much that they meet: in a tip over a circle, in a ridge over a rectangle.

- Shows: with a taper: lines; with a taper: arcs and circles; with a taper: ellipses and splines; with a taper: sides that vanish beside an arc or meet before the end, an arc that grows beyond a circle; a different taper for single sides; several areas with holes in one step, areas that touch
- Settings: Lean of the walls 2 to 8 deg; Slope of the roofs 35 to 60 deg; Height of the towers 34 to 52 mm; Lift of the mould 0 to 140 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::extrusion`

**[Hanging sign of a café](src/solids/extrude/cafe_sign.rs)** (`extrude_cafe_sign`). A sign for the street. The board and its rim come from one ellipse, the letters are pushed out of the board in one step, and the cup is a face that is pushed out a second time with leaning sides. The steam and the iron arm are thin walls along open curves.

- Shows: to two sides, or symmetric; from a plane beside the sketch; outline with an ellipse; outline with splines; letters; several areas at once; of a face of a body; thin walls along an outline, open or closed, to one or both sides
- Settings: Height of the letters 1 to 12 mm; Lean of the letters 0 to 12 deg; Width of the rim 2 to 9 mm; Second push of the cup 1 to 9 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::sketch::area_of_face` `echoes_kernel::solid::extrusion` `echoes_kernel::topology`

**[Pavilion with a wavy roof](src/solids/extrude/pavilion.rs)** (`extrude_pavilion`). A model of a garden pavilion. The roof is a thin wall along three arcs, pushed to both sides. Columns, slanted struts, the back wall and a curtain are outlines on the floor that go up until they meet the underside of the roof, so each of them ends in its own slanted, bent face.

- Shows: up to a curved face or a chain of faces, with a distance beyond it; up to the next body; along any direction, from a plane beside the outline, one or two sides, symmetric; open or closed outline as a surface, up to a face or a chain of faces; thin walls along an outline, open or closed, to one or both sides; from a plane beside the sketch
- Settings: Wave of the roof 15 to 45 deg; How deep the columns stand in the roof 1 to 4 mm; Slant of the outer struts 0 to 0.4; Lift of the roof 0 to 90 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::extrusion` `echoes_kernel::topology`

**[Wall lamp with a folded shade](src/solids/extrude/wall_lamp.rs)** (`extrude_wall_lamp`). A shade of folded paper around a bulb, open at the wall. Its outline is a zigzag that never closes, so there is no area to fill: the push leaves a sheet without any thickness. All its panels lean outwards by the same angle. The steel reflector behind the bulb is a second open outline, pushed straight up.

- Shows: open outline, gives a surface; open outline with a taper
- Settings: Folds of the shade 6 to 14; Lean of the shade 0 to 10 deg; Height of the shade 100 to 160 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::solid::extrusion` `echoes_kernel::solid::sphere`

**[Helical gear pair](src/solids/extrude/twisted_gears.rs)** (`extrude_twisted_gears`). Two gears with slanted teeth. Each is one step: the outline with its teeth and the bore is pushed up while it turns. The teeth of the small gear and of the large one slant opposite ways, so that they mesh at every height.

- Shows: with twist, scale and steps; outline with arcs or circles
- Settings: Slant of the teeth 0 to 30 deg; Width of the gears 14 to 34 mm; Teeth of the small gear 12 to 18
- Calls: `echoes_kernel::measure` `echoes_kernel::solid::twisted`

**[Twisted vase](src/solids/extrude/twisted_vase.rs)** (`extrude_twisted_vase`). A star-shaped outline of flat pleats, pushed up while it turns and grows wider, so that the ridges wind around the vase. The hollow is a round hole in the same outline, and the floor is the start of the same motion without the hole.

- Shows: with twist, scale and steps; outline of lines
- Settings: Turn from foot to mouth 0 to 140 deg; Height 50 to 90 mm; Size of the mouth 0.8 to 1.5; Pleats 5 to 12
- Calls: `echoes_kernel::measure` `echoes_kernel::solid::twisted`

**[Twisted tower](src/solids/extrude/twisted_tower.rs)** (`extrude_twisted_tower`). A tower of glass storeys, each turned a little further and a little narrower than the one below, with a floor slab between two of them. Each storey is one layer: straight from the outline below to the one above, its walls two flat triangles. The crown is a smooth twist to a point.

- Shows: with twist, scale and steps; outline of lines
- Settings: Floors 8 to 24; Turn from street to roof 0 to 180 deg; Size at the roof 0.4 to 1; Height of the crown 20 to 70 mm
- Calls: `echoes_kernel::measure` `echoes_kernel::solid::twisted`

### Revolve (`revolve`)

Turns a flat outline around an axis and makes a body of it: all the way round, part of the way, or until it meets something.

- Built: full turn; part of a turn, one or two sides; outline beside the axis; outline that touches the axis; outline with arcs; outline with ellipses or splines beside the axis; outline with ellipses or splines that reaches the axis; arc whose centre lies across the axis (lemon, apple); open outline, gives a surface; up to a face; a flat face by less than a full turn, around one of its edges; outline with a hole; outline on the other side of the axis; up to a plane or a point; up to a body; to both sides, each up to its own limit; from one limit until another; surface body up to a limit; thin walls; outline whose plane does not hold the axis; thin walls up to a limit

**[Wine carafe and glasses](src/solids/revolve/carafe.rs)** (`revolve_carafe`). A carafe with its stopper and two glasses on a wooden tray. Everything here is a flat outline turned around an upright axis. The carafe is only turned part of the way, so that the wall, the raised bottom and the wine show inside.

- Shows: full turn; part of a turn, one or two sides; outline that touches the axis; outline with arcs; outline with ellipses or splines beside the axis; outline with ellipses or splines that reaches the axis; thin walls
- Settings: Cut away from the carafe 30 to 180 deg; Radius of the belly 48 to 64 mm; Height of the wine 20 to 85 mm; Wall of the glasses 0.8 to 2 mm
- Calls: `echoes_kernel::measure`

**[Belt pulley on two ball bearings](src/solids/revolve/pulley.rs)** (`revolve_pulley`). A loose pulley that leads a belt. The pulley, the two bearing rings with their ball tracks and the spacer are flat outlines drawn left of the axis and turned only part of the way, so that the inside lies open. The hollow rim comes from a second loop inside the pulley's outline.

- Shows: full turn; part of a turn, one or two sides; outline beside the axis; outline with arcs; outline with a hole; outline on the other side of the axis; outline that touches the axis
- Settings: Cut away 45 to 180 deg; Radius of the pulley 54 to 75 mm; Depth of the belt groove 6 to 13 mm; Balls in each bearing 6 to 11
- Calls: `echoes_kernel::measure`

**[Kettle on a stand with a wind shield](src/solids/revolve/kettle.rs)** (`revolve_kettle`). Nothing here is told how far to turn. The spout turns until it meets the body, the handle turns both ways, to a flat seat on one side and to the body on the other, and the front rail runs from one post to the next. The wind shield stops at a point and the thin reflector at a plane.

- Shows: up to a body; up to a face; up to a plane or a point; to both sides, each up to its own limit; from one limit until another; thin walls up to a limit; surface body up to a limit; outline with a hole; outline with arcs; outline that touches the axis; full turn; open outline, gives a surface
- Settings: Radius of the spout's bend 55 to 68 mm; Radius of the handle's arch 46 to 58 mm; Where the wind shield ends 120 to 200 deg; Where the plane stands that ends the reflector -70 to 40 mm
- Calls: `echoes_kernel::measure` `echoes_kernel::solid::revolve_thin_to` `echoes_kernel::solid::revolve_to` `echoes_kernel::topology`

**[Bent phone stand and desk lamp](src/solids/revolve/desk.rs)** (`revolve_desk`). The stand is one strip of sheet. Each bend is a flat end face turned around one of its own edges, and the strip goes on straight from where the bend ends. The lamp shade is one straight line drawn on a plane beside the axis, so it turns into a waisted surface without thickness.

- Shows: a flat face by less than a full turn, around one of its edges; outline whose plane does not hold the axis; open outline, gives a surface; outline that touches the axis; full turn
- Settings: Angle of the back from the table 58 to 80 deg; Length of the back 70 to 110 mm; Height of the front lip 5 to 16 mm; Distance of the shade's plane from the axis 0 to 18 mm
- Calls: `echoes_kernel::curve` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::solid::revolve_aslant` `echoes_kernel::solid::revolve_face` `echoes_kernel::topology`

**[Lemon and apple](src/solids/revolve/fruit.rs)** (`revolve_fruit`). Two fruits, each made by turning one arc. A circle that crosses its axis gives two shapes. The short piece, whose centre lies across the axis, makes a lemon; here a small knob takes the place of its sharp tip. The long piece, with the centre on this side, makes an apple with a hollow at each end.

- Shows: arc whose centre lies across the axis (lemon, apple)
- Settings: Lemon: how far the centre lies across the axis 10 to 27 mm; Apple: how far the centre lies from the axis 6 to 20 mm; Pieces of each fruit 3 to 8
- Calls: `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::cone` `echoes_kernel::solid::revolve`

### Sweep along a path (`sweep`)

Carries a flat outline along a path and makes a body of it: the path can bend, turn corners or wind, and the outline can turn and grow on its way.

- Built: circle along a line, an arc or a spline; any outline along a smooth path; path with sharp corners, mitred; outline that keeps its direction; outline that turns on its way; outline that grows on its way; open outline, gives a surface; path with corners rounded by the outline; path with corners and an outline that turns or grows; path with a corner beside a curve; closed path that comes back turned; along a helix (needs the helix); guided by a second curve, stretching or not; guided by a face (keeps its angle to it); only a part of the path; path that touches or crosses itself: say so; path with corners, cut half way; outline with holes; outline that keeps its direction on a tight bend; corner between an arc and a line; outline that shrinks or turns, measured quickly

**[Model of a stair with an iron balustrade](src/solids/sweep/stair.rs)** (`sweep_stair`). A model, one to ten, of a stair that turns at a landing. The hand rail is one tube carried along a single path with a curl, slopes and corners. A second rail has its corners rounded, and three of the balusters are square bars that turn on their way up.

- Shows: circle along a line, an arc or a spline; path with sharp corners, mitred; path with corners, cut half way; path with corners rounded by the outline; outline that turns on its way; outline with holes
- Settings: Turn of each baluster 0 to 540 deg; Diameter of the rail 4.5 to 7.5 mm; Risers in each flight 4 to 7
- Calls: `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::sweep` `echoes_kernel::solid::sweep_by`

**[Model of an alpine horn](src/solids/sweep/horn.rs)** (`sweep_horn`). The long wooden horn of the mountains, as a model. A thin ring is carried along the bent body and grows evenly on its way. The bell is the same ring carried along a short straight line, with a second curve beside it that says how large the ring has to be at each place.

- Shows: circle along a line, an arc or a spline; outline that grows on its way; guided by a second curve, stretching or not; outline with holes
- Settings: What the guide does to the ring (grows it, stretches it); Radius of the bell 4.5 to 8 mm; Radius where the bell begins 1.8 to 3 mm; Share of the radius that is open 0.7 to 0.92
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::cone` `echoes_kernel::solid::sweep` `echoes_kernel::solid::sweep_by`

**[Two endless sculptures](src/solids/sweep/knot.rs)** (`sweep_knot`). A square bar is carried once around a circle and turns on the way, so its end meets its start a quarter further on: one side of the ring goes on into the next. Beside it a round bar runs along twelve straight pieces that make a knot, back to a hair before its start.

- Shows: any outline along a smooth path; outline that turns on its way; closed path that comes back turned; path with sharp corners, mitred; path with corners, cut half way; path that touches or crosses itself: say so
- Settings: Quarter turns of the ring 1 to 3; Side of the square bar 4 to 7 mm; Diameter of the knot's bar 2.5 to 5.5 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::sweep`

**[Slide around a tower](src/solids/sweep/slide.rs)** (`sweep_slide`). A tower on a playground with a slide that winds down around it. The trough of the slide is carried along a helix and keeps its angle to the wall of the tower all the way. The flag is a single line carried along a wavy path: that gives a sheet without thickness.

- Shows: along a helix (needs the helix); guided by a face (keeps its angle to it); only a part of the path; open outline, gives a surface; outline that keeps its direction; any outline along a smooth path; path with corners and an outline that turns or grows
- Settings: Width of the trough 5 to 9 mm; Way down in one turn 11 to 18 mm; Share of the slide that is built 0.3 to 1
- Calls: `echoes_kernel::measure` `echoes_kernel::solid::cone` `echoes_kernel::solid::sweep_by`

**[Table mirror with an arched frame](src/solids/sweep/mirror.rs)** (`sweep_mirror`). One moulding, carried around the mirror along a single closed path. The straight sides meet the arch in a corner. There the moulding of the side and that of the arc both go on straight ahead until they meet, so that every edge of the profile runs through, and nothing has to be sawn or filled.

- Shows: path with a corner beside a curve
- Settings: Rise of the arch 20 to 100 mm; Width of the moulding 12 to 26 mm; Height of the straight sides 80 to 160 mm
- Calls: `echoes_kernel::common` `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::sweep`

### Sweep of a body (`sweep_solid`)

Makes the room that a body passes through while it moves along a path, so that one can cut it out or see what stands in its way.

- Built: the room that a moving tool passes through

**[Kitchen with its doors open](src/solids/sweep_solid/kitchen.rs)** (`sweep_solid_kitchen`). Three units at a scale of 1 to 10. A drawer is pulled out, the flap of the oven falls down and the door of the fridge turns. The clear bodies are the rooms that they pass through on their way. The red body is where the flap would hit the stool.

- Shows: the room that a moving tool passes through
- Settings: Opening of the fridge 15 to 120 deg; Opening of the oven 15 to 90 deg; Pull of the drawer 5 to 50 mm; Distance of the stool 30 to 70 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::intersect` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::sweep_solid` `echoes_kernel::turn`

**[Marble run on the milling machine](src/solids/sweep_solid/milling.rs)** (`sweep_solid_milling`). A board of wood gets its grooves from two cutters. A ball cutter runs along lines and bends and leaves the round groove in which a marble rolls. A flat cutter goes in zigzag and leaves a groove with a flat floor. Each groove is the room that the head of the cutter passes through, taken away from the board.

- Shows: the room that a moving tool passes through
- Settings: Radius of the ball cutter 4 to 9 mm; Depth of the round groove 3 to 12 mm; Radius of the flat cutter 2 to 6 mm; Depth of the flat groove 2 to 14 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::cone` `echoes_kernel::solid::sphere` `echoes_kernel::solid::sweep_solid`

**[Gripper that carries a box over a wall](src/solids/sweep_solid/gripper.rs)** (`sweep_solid_gripper`). A gripper lifts a box from one table, goes over a wall and puts it down on the other one. The clear body is the room that the gripper and its box need for this way. Nothing else may stand in it: where the wall does, the design shows it in red.

- Shows: the room that a moving tool passes through
- Settings: Lift of the gripper 40 to 130 mm; Height of the wall 60 to 150 mm; Width of the box 16 to 50 mm; Way to the side on the way over 0 to 60 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::intersect` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::sweep_solid`

### Pipe (`pipe`)

Carries a round, square or triangular section, full or hollow, along lines and curves and makes a tube or a bar of it.

- Built: round, square and triangular section, hollow or full, along edges and curves with corners; along a smooth closed spline; along a large helix; hollow, along many bends; along conics; along a curve beside a spline

**[Bicycle with a tube frame](src/solids/pipe/bicycle.rs)** (`pipe_bicycle`). A road bicycle built almost wholly of pipes. Every frame tube is a hollow pipe of its own, the drop bar is one pipe along a path with rounded corners, the rims are hollow squares and the tyres round rings.

- Shows: round, square and triangular section, hollow or full, along edges and curves with corners
- Settings: Section of the lower tube (round, square, triangle); Width of the lower tube 28 to 42 mm; Wall of the frame tubes 1 to 4 mm; Radius of the bends of the bar 24 to 45 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::solid::pipe`

**[Water tank with a heating coil](src/solids/pipe/tank.rs)** (`pipe_tank`). A heating tank on a stand, its front cut away. A heating bar dives to the floor of the tank, runs to and fro and comes up again; hollow tubes through the wall feed it. The stand is welded from square tubes with mitred corners.

- Shows: round, square and triangular section, hollow or full, along edges and curves with corners
- Settings: Runs of the coil to and fro 3 to 5; Diameter of the tube 18 to 26 mm; Bends, as a share of half the spacing 0.5 to 1; Share of the coil that is laid 0.25 to 1
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::solid::pipe`

**[Cantilever chair of one square tube](src/solids/pipe/chair.rs)** (`pipe_chair`). A chair whose whole frame is one square tube along one path, with a wooden seat and back. The tube ends stay open above the back and get plugs, which float above them.

- Shows: round, square and triangular section, hollow or full, along edges and curves with corners
- Settings: Corners of the tube (bent, mitred, mitred, round outside); Radius of the bends 30 to 80 mm; Side of the square tube 24 to 40 mm; Wall of the tube 1.5 to 5 mm
- Calls: `echoes_kernel::measure` `echoes_kernel::solid::pipe`

**[Wrought bracket with a hanging sign](src/solids/pipe/sign.rs)** (`pipe_sign`). An arm and a scrolled brace forged from triangular bar carry a sign. The scroll is one path of a line and quarter circles that get smaller; rings of round bar hang from the arm.

- Shows: round, square and triangular section, hollow or full, along edges and curves with corners
- Settings: Side of the triangular bar 14 to 24 mm; Quarter turns of the scroll 3 to 7; Length of the arm 600 to 760 mm; Hollow bar on or off
- Calls: `echoes_kernel::measure` `echoes_kernel::solid::pipe` `echoes_kernel::solid::torus`

### Loft through outlines (`loft`)

Lays a smooth or straight skin through outlines in a row and makes a body or a surface of it: a hull, a sail, a duct from square to round, a twisted ring.

- Built: two outlines of lines, same number of corners; two outlines, bent or different; many outlines; with holes; to a point at an end; back to the first outline (closed); along rails; along a centre line; open outlines, gives a surface; rails together with holes, in a closed loft, or around a corner; closed centre line; closed loft whose outline comes back turned to another corner; ends that begin in a given direction or with a given strength; ends that go on smoothly from the faces beside them (G1, G2); round tip at a point; straight (ruled) between all outlines; corners of the outlines joined by hand; says when the skin crosses itself between two outlines; outlines with different numbers of corners; an edge as the first or last section; centre line around a corner; where a loft begins on an outline

**[Model sailing boat](src/solids/loft/sailing_boat.rs)** (`loft_sailing_boat`). A boat for a shelf. The hull is one loft through five frames that ends in the sharp edge of the stem. The two sails are surfaces through curved lines that follow mast, stay and the curved back edge. Keel, cabin and bulb are lofts, too.

- Shows: many outlines; an edge as the first or last section; corners of the outlines joined by hand; open outlines, gives a surface; along rails; to a point at an end; two outlines of lines, same number of corners; round tip at a point; straight (ruled) between all outlines
- Settings: Width of the hull 10 to 16 mm; Depth of the hull 5 to 8.5 mm; Belly of the sails 1 to 4.5 mm; Depth of the keel 4.5 to 10.5 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::solid::loft_with`

**[Extraction hood over a stove](src/solids/loft/range_hood.rs)** (`loft_range_hood`). Four lofts in a row carry the air. The canopy has flat walls between two rectangles, the next piece turns the rectangle into a circle, a pipe follows a line around the corner, and the mouth at its end widens without a kink.

- Shows: with holes; straight (ruled) between all outlines; two outlines of lines, same number of corners; two outlines, bent or different; outlines with different numbers of corners; ends that begin in a given direction or with a given strength; centre line around a corner; along a centre line; ends that go on smoothly from the faces beside them (G1, G2)
- Settings: Radius of the duct 4.5 to 7 mm; Height of the transition 8 to 17 mm; Thickness of the walls 0.5 to 1.25 mm; Reach of the pipe to the side 13 to 23 mm; Cut open on or off
- Calls: `echoes_kernel::curve` `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::solid::loft_with`

**[Trophy with a twisted ring](src/solids/loft/trophy.rs)** (`loft_trophy`). A ring without a beginning. Squares stand around a circle, each turned a little further than the one before, and the last leads back to the first, so that the faces arrive at another corner. The plinth is a straight loft between two octagons.

- Shows: back to the first outline (closed); closed loft whose outline comes back turned to another corner; straight (ruled) between all outlines; many outlines; two outlines of lines, same number of corners
- Settings: Corners by which the ring turns 1 to 4; Squares around the ring 20 to 40; Thickness of the ring 6 to 12 mm
- Calls: `echoes_kernel::measure` `echoes_kernel::solid::loft_with`

**[Perfume bottle with stopper](src/solids/loft/perfume.rs)** (`loft_perfume`). The glass is one loft through two squares with round holes: four rails from corner to corner give it its belly. The stopper ends in a round tip, and a collar that follows a closed circle sits around the neck.

- Shows: along rails; rails together with holes, in a closed loft, or around a corner; with holes; closed centre line; along a centre line; back to the first outline (closed); round tip at a point; to a point at an end
- Settings: Belly of the bottle 11 to 18 mm; Height of the glass 26 to 40 mm; Height of the stopper 9 to 20 mm; Cut open on or off
- Calls: `echoes_kernel::cut` `echoes_kernel::solid::loft_with`

**[Air ducts on a roof](src/solids/loft/roof_ducts.rs)** (`loft_roof_ducts`). Two ducts of sheet metal come out of a roof and bend to the side. Each is a straight loft through five frames. In the front duct somebody turned the third frame: when its walls would go through each other, the loft makes no body but says so, with a place and the frames between which it happens.

- Shows: says when the skin crosses itself between two outlines; with holes
- Settings: Tilt of the third frame of the front duct -60 to 60 deg; Width of the ducts 40 to 70 mm; Height of the ducts 30 to 46 mm
- Calls: `echoes_kernel::crosses_itself` `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::solid::loft_with`

**[Door knocker with a twisted ring](src/solids/loft/door_knocker.rs)** (`loft_door_knocker`). Square outlines with round corners stand across an oval line, each turned by 30 degrees more than the one before. The loft follows the line all around, joins every outline to the next one where it twists least, and arrives at the corner where it began.

- Shows: closed centre line; back to the first outline (closed); many outlines
- Settings: Whole turns of the outline 1 to 3; Thickness of the ring 6 to 9 mm; Half width of the ring 20 to 28 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::solid::loft_with` `echoes_kernel::solid::pipe` `echoes_kernel::solid::sphere`

### Rib and web (`rib`)

Draws an open line and fills everything between it and a body to make a rib, or a whole net of them as a web. The same line can cut a groove instead, and it can be turned around an axis to make collars and ring grooves.

- Built: rib from an open line to the body, thickness to one or both sides, with depth; web: a net of ribs across a hollow; slot from an open line out of the body; around an axis, full or in part; groove around an axis, full or in part

**[Cast angle bracket](src/solids/rib/bracket.rs)** (`rib_bracket`). A heavy angle for holding work on a machine table. Each rib is one open line from leg to leg, and the operation fills everything between the line and the legs. The outer ribs grow to one side of their line only, so that they end flush. One rib follows an arc, and one has a depth and stays open below.

- Shows: rib from an open line to the body, thickness to one or both sides, with depth
- Settings: Thickness of a rib 4 to 12 mm; Length of each leg 70 to 120 mm; Width of the open brace 8 to 18 mm; Show the lines of the ribs on or off
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::plastic::rib`

**[Base of a control box](src/solids/rib/tray.rs)** (`rib_tray`). An open moulded box. A web of thin ribs, drawn as a flat net of lines with rings for the screws, stiffens the floor; the lines are lengthened until they reach the walls. The notches for the cables are grooves: an open line says what is cut away above it.

- Shows: web: a net of ribs across a hollow; slot from an open line out of the body
- Settings: Ribs from front to back 2 to 5; Thickness of a rib 1.5 to 4 mm; Height of the ribs 5 to 18 mm; Width of the cable notch 16 to 36 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::plastic::slot` `echoes_kernel::plastic::web`

**[Drive spindle with pulley and cam](src/solids/rib/spindle.rs)** (`rib_spindle`). Everything on this shaft is drawn as an open line beside its axis. A full turn of one line makes the pulley, another cuts the groove for a round belt into it and one for a retaining ring near the end. A part of a turn makes the cam, and a part of a turn cuts the pocket for a feather key.

- Shows: around an axis, full or in part; groove around an axis, full or in part
- Settings: Radius of the pulley 26 to 40 mm; Depth of the belt groove 4 to 11 mm; How far round the cam goes 60 to 300 deg; How far round the key pocket goes 40 to 140 deg
- Calls: `echoes_kernel::common` `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::plastic::round_rib` `echoes_kernel::plastic::round_slot`

### Hole (`hole`)

Makes holes as a drill does: through everything, to a depth, or up to a face, with room for the head of a screw and with the sizes of the standards.

- Built: straight, to a depth, through all, up to a face; with a counterbore; with a countersink; with a drill tip of any angle; at points of a sketch, at the centre of a circle, by distances from edges; clearance and tapped holes from a table of sizes; with a leaning wall for tapered pipe threads

**[Hydraulic manifold](src/solids/hole/manifold.rs)** (`hole_manifold`). A block that spreads oil from one long channel to several ports. Every channel is one hole step: the long one goes through the whole block, the ports go down until they meet it, and two screw holes stop in the material with the point that a drill leaves.

- Shows: straight, to a depth, through all, up to a face; with a counterbore; with a drill tip of any angle
- Settings: Ports 2 to 5; Diameter of the long channel 8 to 16 mm; Depth of the screw holes 8 to 19 mm; Drill point at the bottom on or off
- Calls: `echoes_kernel::cut` `echoes_kernel::hole::for_pipe` `echoes_kernel::hole::hole` `echoes_kernel::moved` `echoes_kernel::topology`

**[Bolted gearbox cover](src/solids/hole/gear_cover.rs)** (`hole_gear_cover`). A round cover on its housing, held by socket head screws. One hole step makes all screw holes of the cover: the size of the screw gives the clearance and the counterbore from the table of the standard. The housing gets the smaller holes into which the thread is cut.

- Shows: with a counterbore; with a countersink; clearance and tapped holes from a table of sizes; at points of a sketch, at the centre of a circle, by distances from edges
- Settings: Screw (M6, M4, M5, M8); Head (Socket head, Flat head); Number of screws 3 to 10; Hole for the shaft 10 to 40 mm; Distance between the parts 0 to 60 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::hole::for_screw` `echoes_kernel::hole::for_thread` `echoes_kernel::hole::hole` `echoes_kernel::hole::seat` `echoes_kernel::join` `echoes_kernel::moved` `echoes_kernel::solid` `echoes_kernel::topology`

**[Spray pipe with a slanted inlet](src/solids/hole/spray_pipe.rs)** (`hole_spray_pipe`). A pipe that sprays water from a spiral of nozzle holes. Each hole starts on the round outside and is square to it there, and Next lets it stop after the first wall, so the other side of the pipe stays whole. The inlet on the block is one more hole, drilled at an angle until it meets the inside of the pipe.

- Shows: straight, to a depth, through all, up to a face; with a countersink
- Settings: Nozzles 4 to 20; Diameter of a nozzle 1 to 5 mm; Turn from nozzle to nozzle 0 to 60 deg; Slant of the inlet 0 to 40 deg
- Calls: `echoes_kernel::cut` `echoes_kernel::hole::hole` `echoes_kernel::hole::on_face` `echoes_kernel::join` `echoes_kernel::moved` `echoes_kernel::topology`

**[Tee for water pipes](src/solids/hole/pipe_tee.rs)** (`hole_pipe_tee`). A tee with three mouths for taper pipe threads. Such a thread is tight because its wall leans: 1 mm on each side for 32 mm of depth, so the pipe wedges itself in as it is turned. The hole step makes this leaning wall as a taper reamer does. The thread is cut into it afterwards, and is not shown here.

- Shows: with a leaning wall for tapered pipe threads
- Settings: Size of the pipe (1/2, 3/8, 3/4); Kind of thread (Rc, NPT); Depth of the leaning holes 10 to 20 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::hole::drill` `echoes_kernel::hole::for_pipe` `echoes_kernel::hole::hole` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::topology`

### Thread (`thread`)

Cuts a screw thread by the name it has on a drawing into a pin or a hole, or makes a whole threaded rod: metric, inch, pipe and the forms of lead screws.

- Built: table of sizes: ISO metric, UN, pipe, trapezoid; shown only by its data; cut into the body: outside and inside, left and right, with run-out; ACME, square with one and two starts, buttress, round; a rod that is all thread, with chamfers; bolt in its nut with a gap for printing, cut open

**[Bolted joint for printing](src/solids/thread/bolted_joint.rs)** (`thread_bolted_joint`). A hexagon bolt clamps two plates with a washer and a nut. The thread is cut into the bolt from outside, with a run-out towards the smooth shank, and into the nut from inside. Both have the same gap, so that the parts can be printed and still turn.

- Shows: table of sizes: ISO metric, UN, pipe, trapezoid; cut into the body: outside and inside, left and right, with run-out; bolt in its nut with a gap for printing, cut open
- Settings: Size (M12, M8, M16); Gap on each part 0.05 to 0.25 mm; Thickness of both plates together 14 to 30 mm; Left-hand thread on or off
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::cone` `echoes_kernel::thread::find`

**[Water tap with hose union](src/solids/thread/tap_connection.rs)** (`thread_tap_connection`). The tap screws into the wall fitting with a sealing pipe thread that lies on a slight cone, R 1/2 in Rc 1/2. The hose is held by a fluted union nut with a parallel pipe thread inside, which turns freely on the thread of the spout and presses a rubber washer tight.

- Shows: table of sizes: ISO metric, UN, pipe, trapezoid; cut into the body: outside and inside, left and right, with run-out
- Settings: Thread of the hose union (G 3/4, G 1); Union nut screwed back, turns 0 to 3; Turn of the lever 0 to 90 deg
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::solid::cone` `echoes_kernel::solid::sphere` `echoes_kernel::thread::find`

**[Bench press with lead screw](src/solids/thread/screw_press.rs)** (`thread_screw_press`). A small press for gluing and pressing. The lead screw has a thread for moving loads: at the start a trapezoid thread with two starts, which lifts twice as far with each turn. The nut in the top beam is cut open so that screw and nut can be seen working together.

- Shows: table of sizes: ISO metric, UN, pipe, trapezoid; cut into the body: outside and inside, left and right, with run-out; ACME, square with one and two starts, buttress, round; bolt in its nut with a gap for printing, cut open
- Settings: Form of the thread (Tr 20x8 P4, Sq 20x4, Sq 20x8 P4, 3/4-6 ACME, S 20x4, Rd 20x1/8); Turns up 0 to 2; Gap between screw and nut 0.1 to 0.3 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::solid::sphere` `echoes_kernel::thread::find`

**[Turnbuckle with eye bolts](src/solids/thread/turnbuckle.rs)** (`thread_turnbuckle`). Turning the frame pulls both eyes together or pushes them apart, because one end has a right-hand thread and the other a left-hand one. The eye bolts are made as rods that are all thread, with a chamfer at each end; the inside threads are cut into the two bosses of the frame.

- Shows: table of sizes: ISO metric, UN, pipe, trapezoid; cut into the body: outside and inside, left and right, with run-out; a rod that is all thread, with chamfers
- Settings: Size (5/8-11 UNC, 1/2-13 UNC, 3/4-10 UNC); Turns taken up 0 to 3; Chamfer at the ends of the bolts 0.5 to 2 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::solid::torus` `echoes_kernel::thread::find`

**[Valve body with marked threads](src/solids/thread/valve_body.rs)** (`thread_valve_body`). A valve body with two pipe ports, four screw holes, a threaded neck and its gland nut. No thread is cut: every wall stays smooth and only carries data, with size, pitch and length, which drawings, parts lists and files can read. Thin wires show where the data lies.

- Shows: shown only by its data
- Settings: Threads shown as (rings, drawing lines); Thread of the screw holes (M6, M8); Gland nut lifted 13 to 34 mm; Body shown clear on or off; A really cut neck beside it on or off
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::torus` `echoes_kernel::thread::find` `echoes_kernel::thread::mark` `echoes_kernel::topology`

### Coil (`coil`)

Winds an outline around an axis: a spring of round, square or triangular wire, a flat spiral, or the springs of catalogues with closed ends, hooks and legs.

- Built: spring with round, square or triangular section; by turns and height, turns and pitch, height and pitch; with a taper; flat spiral; compression spring, open and closed, as cut and ground; tension spring with hooks, torsion spring with legs

**[Ballpoint pen](src/solids/coil/pen.rs)** (`coil_pen`). The spring that every retractable pen has. It stands around the thin end of the refill, between a step inside the tip and a collar on the refill, and pushes the refill back. The tip is cut open. The ends of the spring can be made in four ways.

- Shows: compression spring, open and closed, as cut and ground
- Settings: Ends of the spring (Closed and ground, Closed as cut, Open as cut, Open and ground); Length of the spring 9 to 13 mm; Active turns 2 to 4
- Calls: `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::revolve` `echoes_kernel::spring::compression` `echoes_kernel::turn`

**[Battery spring of a flashlight](src/solids/coil/flashlight.rs)** (`coil_flashlight`). A conical spring in the tail cap presses the battery against the lamp. The wire can be round, square or triangular, and the same spring can be given by its turns and height, its turns and pitch, or its height and pitch. The flashlight is cut open.

- Shows: spring with round, square or triangular section; by turns and height, turns and pitch, height and pitch; with a taper
- Settings: Section of the wire (Round, Square, Triangular); The size is given by (Turns and height, Turns and pitch, Height and pitch); Taper of the cone -20 to 0 deg; Height of the spring 8 to 11 mm; Turns 2 to 4
- Calls: `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::revolve` `echoes_kernel::spring::coil` `echoes_kernel::spring::wire` `echoes_kernel::turn`

**[Springs of a clock](src/solids/coil/clock.rs)** (`coil_clock`). A clock has two flat spirals. The mainspring is a band that is wound tight in its barrel and drives the wheels. The hairspring is a much finer band on the balance wheel and sets the beat. Both are coils that grow outwards and do not climb.

- Shows: flat spiral
- Settings: Turns of the mainspring 4 to 6; From turn to turn of the mainspring 1.4 to 2.1 mm; Turns of the hairspring 4 to 7
- Calls: `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::spring::coil`

**[Spring balance](src/solids/coil/balance.rs)** (`coil_balance`). The load hangs on the lower hook of a tension spring whose upper hook hangs on a pin in the case. The heavier the load, the further the turns part, and the pointer moves down the scale by as much. The case is cut open.

- Shows: tension spring with hooks, torsion spring with legs
- Settings: Load in kilograms 0 to 5; Turns of the spring 5 to 9
- Calls: `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::solid::revolve` `echoes_kernel::spring::tension`

**[Clothes peg](src/solids/coil/peg.rs)** (`coil_peg`). A torsion spring holds the two halves of the peg. Its coil lies in a notch at the joint, cut open here at the front, and its two legs lie in shallow grooves on the outer faces of the handles. When the handles are pressed together, the legs go with them and the coil is wound further.

- Shows: tension spring with hooks, torsion spring with legs
- Settings: Each half pressed by 0 to 5 deg; Whole turns of the spring 3 to 6; Thickness of the wire 0.8 to 1.2 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::spring::tension` `echoes_kernel::turn`

### Emboss and engrave on a face (`emboss`)

Raises outlines or a relief from a face or sinks them into it: flat, around a cylinder or a cone without stretching, or onto a free face. The walls can lean, as a mould needs it.

- Built: on a flat face, raised or sunk; wrapped around a cylinder or a cone; on a free face

**[Embossing rolling pin](src/solids/emboss/dough_roller.rs)** (`emboss_dough_roller`). A wooden rolling pin for biscuits. Stars, diamonds or leaves go all around the barrel, without a seam and without stretching: the flat drawing is wrapped around the cylinder. Raised motifs press hollows into the dough, sunk ones leave raised shapes on it.

- Shows: wrapped around a cylinder or a cone
- Settings: Motif (Stars, Diamonds, Leaves); Motifs around the barrel 5 to 8; Motifs (Raised, Sunk); Height or depth 1 to 2.5 mm; Lean of the walls 0 to 25 deg
- Calls: `echoes_kernel::deform::emboss` `echoes_kernel::join` `echoes_kernel::measure`

**[Measuring beaker](src/solids/emboss/measuring_beaker.rs)** (`emboss_measuring_beaker`). A beaker with a scale in millilitres on its conical wall. The marks are drawn on the unrolled cone, as arcs around its tip, so every mark is level and keeps its length. Each stands where the beaker holds that much.

- Shows: wrapped around a cylinder or a cone
- Settings: Radius at the top 31 to 40 mm; A mark every (10 ml, 20 ml); Marks (Raised, Cut in); Height or depth of the marks 0.6 to 1 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::deform::emboss` `echoes_kernel::join` `echoes_kernel::solid::cone` `echoes_kernel::solid::torus`

**[Instrument dial and knob](src/solids/emboss/dial_knob.rs)** (`emboss_dial_knob`). The setting dial of an instrument. Its flat ring carries a scale over three quarters of a turn, sunk in or raised, with numbers; the knob on it carries a raised arrow. The walls of the marks lean, so that a mould would let go of them.

- Shows: on a flat face, raised or sunk
- Settings: Scale (Sunk, Raised); Numbered steps 4 to 10; Depth or height of the scale 0.6 to 1.4 mm; Height of the pointer 0.6 to 3 mm; Lean of the walls 0 to 20 deg
- Calls: `echoes_kernel::cut` `echoes_kernel::deform::emboss` `echoes_kernel::join`

**[Remote control for a gate](src/solids/emboss/remote.rs)** (`emboss_remote`). The case is a smooth pebble: a loft through five outlines. Onto its free back go a raised arrow, the button that opens the gate, a sunk line that parts it from the front, and sunk dimples for the thumb. Seen from where each mark sits, its lengths and directions are true.

- Shows: on a free face
- Settings: Diameter of the thumb dimples 1.8 to 3.2 mm; Thumb dimples 2 to 4; Depth of the dimples and the line 0.4 to 1 mm; Height of the arrow 0.4 to 1.4 mm
- Calls: `echoes_kernel::deform::emboss` `echoes_kernel::solid::loft` `echoes_kernel::topology`

### Screw boss (`boss`)

Makes a screw boss: a post for a screw with ribs, a rounded foot and holes. It can make both halves of a screwed joint at once, with a collar on one that centres in a recess of the other.

- Built: two halves with holes, ribs and rounded foot

**[Remote control in two halves](src/solids/boss/remote_control.rs)** (`boss_remote_control`). The case of a remote control: a back and a front that are screwed together from behind. One step makes both bosses of each screw, the one in the back with a hole for the head and the one in the front with a hole for the thread. A collar fits into a recess, so the halves cannot shift.

- Shows: two halves with holes, ribs and rounded foot
- Settings: Diameter of a boss 7 to 8.5 mm; Ribs on every boss 2 to 6; Slope of the ribs 15 to 45 deg; Rounding at the foot 0 to 1.5 mm; Gap between the two bosses 0 to 0.5 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::hole::for_screw` `echoes_kernel::hole::for_thread` `echoes_kernel::hole::seat` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::plastic::screw_boss`

**[Sensor box with a screwed board](src/solids/boss/sensor_box.rs)** (`boss_sensor_box`). A small box for a sensor. Four bosses grow out of its floor, each with ribs, a rounded foot and a hole for the thread. The circuit board rests on them and is screwed down, so it never touches the floor.

- Shows: two halves with holes, ribs and rounded foot
- Settings: How far the board is taken out 0 to 36 mm; Height of the bosses 7 to 14 mm; Diameter at the top 6 to 8 mm; Lean of the sides 0 to 5 deg; Ribs on every boss 2 to 4
- Calls: `echoes_kernel::cut` `echoes_kernel::hole::for_thread` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::plastic::boss`

**[Battery bay with a screwed cover](src/solids/boss/battery_cover.rs)** (`boss_battery_cover`). The back of a hand-held device with room for two cells. One screw holds the cover. The step makes the boss with its thread in the device and the matching boss under the cover, with a countersink for the head.

- Shows: two halves with holes, ribs and rounded foot
- Settings: Diameter of the boss 7.5 to 10 mm; Ribs on each boss 2 to 4; Height at which the bosses meet 11 to 15 mm; Rounding at the foot 0 to 1.5 mm; Front cut open on or off
- Calls: `echoes_kernel::cut` `echoes_kernel::hole::for_screw` `echoes_kernel::hole::for_thread` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::plastic::screw_boss`

### Box (`box`)

Makes a box from the place of its middle, the directions of its three sides and their lengths. It can stand in space at any slant.

- Built: along any axes

**[Chest of drawers](src/solids/box_solid/drawer_chest.rs)** (`box_drawer_chest`). A piece of furniture made of nothing but boxes: board, legs, drawers and handles. A drawer is one box with a smaller box taken out of it. The case is one large box, and a row of boxes makes the room for the drawers.

- Shows: along any axes
- Settings: Rows of drawers 2 to 5; Drawers side by side 1 to 3; How far they are open 0 to 0.9; Width of the chest 700 to 1200 mm; Thickness of the boards 12 to 30 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::solid::cuboid`

**[Spiral stair](src/solids/box_solid/spiral_stair.rs)** (`box_spiral_stair`). A spiral stair, one tenth of its real size. Column, steps, posts and handrail are all boxes. Each box gets its own directions: a step points away from the column, and a beam of the handrail leans from the top of one post to the next.

- Shows: along any axes
- Settings: Steps 6 to 24; Turn from step to step 15 to 32 deg; Height of one step 14 to 22 mm; Length of a step 60 to 120 mm
- Calls: `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::solid::cuboid`

**[Six-piece wooden puzzle](src/solids/box_solid/burr_puzzle.rs)** (`box_burr_puzzle`). Six square bars that lock each other in the shape of a star. Every bar is a box, and every notch is made with one more box. Only the smooth yellow bar can move at first; the others come out one after the other in one fixed order.

- Shows: along any axes
- Settings: Pieces taken out 0 to 5; Half the thickness of a bar 6 to 14 mm; Length of a bar, in thicknesses 3 to 6; Play between the pieces 0 to 1 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::intersect` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::cuboid`

### Wedge (`wedge`)

Makes a block between two rectangles: the upper end may be smaller or larger than the lower one, shifted to the side, turned, or shrunk to a ridge or a tip.

- Built: box whose upper end is smaller or shifted; upper end turned against the lower one; regular prism or pyramid

**[Grain hopper](src/solids/wedge/hopper.rs)** (`wedge_hopper`). A steel bin whose funnel leads to a small outlet at one side. The funnel is a wedge with a larger upper end that is shifted against the lower one, hollowed out by a second wedge. The legs are wedges as well, and the heap of grain is one that ends in a tip.

- Shows: box whose upper end is smaller or shifted
- Settings: Length of the bin 240 to 360 mm; Width of the outlet 40 to 110 mm; Outlet beside the middle 0 to 120 mm; Height of the funnel 130 to 260 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::half_space` `echoes_kernel::solid::wedge`

**[Chapel with a crooked spire](src/solids/wedge/chapel.rs)** (`wedge_chapel`). A roof is a block that ends in a ridge, a spire one that ends in a tip, and a buttress leans against its wall because its upper end is thinner and shifted. The choir behind has eight corners, and so has its roof.

- Shows: box whose upper end is smaller or shifted; regular prism or pyramid
- Settings: Length of the ridge 40 to 196 mm; Height of the roof 30 to 90 mm; Height of the spire 70 to 180 mm; Tip of the spire to the side 0 to 30 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::solid::pyramid` `echoes_kernel::solid::sphere` `echoes_kernel::solid::wedge`

**[Number pad](src/solids/wedge/keypad.rs)** (`wedge_keypad`). The cap of a key is a block with a smaller upper end, and a second, thinner block hollows it out from below. The upper ends are shifted by another amount in each row, so that the rows bow towards the hand.

- Shows: box whose upper end is smaller or shifted
- Settings: Width of the top of a key 9 to 16 mm; Shift from row to row 0 to 1.5 mm; Height of a key 6 to 13 mm; Rows 3 to 6
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::wedge`

**[Twisted tower](src/solids/wedge/twisted_tower.rs)** (`wedge_twisted_tower`). Every storey is a block whose upper end is a little smaller than the lower one and turned against it. The glass on its four sides is twisted, yet made of straight lines only. Flat plates lie between the storeys.

- Shows: box whose upper end is smaller or shifted; upper end turned against the lower one
- Settings: Turn from the foot to the top 0 to 180 deg; Width of the top as a part of the foot 0.4 to 1; Storeys 6 to 18; Height of a storey 12 to 24 mm
- Calls: `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::solid::cuboid` `echoes_kernel::solid::pyramid` `echoes_kernel::solid::twisted_wedge` `echoes_kernel::solid::wedge`

### Cylinder and cone (`cylinder`)

Makes a round bar between two points, each end with a radius of its own. With the same radius at both ends it is a cylinder, with two it is a cone, and with 0 it ends in a tip. It may also be only a slice, by an angle.

- Built: cylinder; cone, with or without a tip; only a slice of it by an angle

**[Lathe spindle with centre and pulley](src/solids/cylinder/spindle.rs)** (`cylinder_spindle`). The turning heart of a small lathe. Every step is a cylinder and every slope a cone. The nose holds a pointed centre in a conical seat, and the pulley at the back has V grooves made of two cones each.

- Shows: cylinder; cone, with or without a tip
- Settings: Slope of the seat in the nose 5 to 12 deg; How far the centre is pulled out 0 to 60 mm; Angle of the point 45 to 90 deg; Grooves of the pulley 1 to 3
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::cone`

**[Table lamp with a cone shade](src/solids/cylinder/table_lamp.rs)** (`cylinder_table_lamp`). A lamp in which every part is a cylinder or a cone. The shade is a thin cone: a smaller cone taken out of a larger one. The cord of its switch ends in a cone with a tip.

- Shows: cylinder; cone, with or without a tip
- Settings: Height of the stem 100 to 220 mm; Radius of the shade at the bottom 80 to 130 mm; Radius of the shade at the top 35 to 75 mm; Height of the shade 80 to 140 mm; Cut a quarter out of the shade on or off
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::solid::cone` `echoes_kernel::solid::sphere`

**[Engine cylinder with piston, cut open](src/solids/cylinder/engine.rs)** (`cylinder_engine`). The heart of a small air-cooled engine. Liner, fins, piston, rings, pin and crank are all cylinders; the rod is a cone between two eyes. The front half of the hot parts is cut away.

- Shows: cylinder; cone, with or without a tip
- Settings: Angle of the crank 0 to 360 deg; Diameter of the piston 60 to 80 mm; Way of the piston 40 to 60 mm; Cooling fins 3 to 9
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::solid::cone`

**[Cake with a piece pulled out](src/solids/cylinder/layer_cake.rs)** (`cylinder_layer_cake`). Sponge, cream and icing are cylinders of which only a slice is made, by an angle. The cake takes all of the turn but one piece, and that piece is made by the same call with the rest of the angle.

- Shows: only a slice of it by an angle
- Settings: Angle of a piece 20 to 180 deg; Radius of the cake 85 to 130 mm; Layers of sponge 1 to 5; How far the piece is pulled out 0.5 to 110 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::solid::cone` `echoes_kernel::solid::cone_slice` `echoes_kernel::solid::sphere`

### Ball (`sphere`)

Makes a ball from its middle and its radius. Balls are parts of their own, and they are the tools that hollow out sockets, pockets and dishes. A slice by an angle and a zone between two planes are parts of a ball.

- Built: whole; a slice or a zone of it

**[Deep groove ball bearing with cage](src/solids/sphere/bearing.rs)** (`sphere_bearing`). Balls run in a groove between an inner and an outer ring. A cage keeps them apart. Its pockets are made by taking balls out of a ring, a little larger than the balls that sit in them.

- Shows: whole
- Settings: Balls 6 to 11; Diameter of a ball 12 to 18 mm; Room between ball and groove 0 to 0.5 mm; Lift the cage and balls out 0 to 60 mm; Cut a quarter out of the rings on or off
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::cone` `echoes_kernel::solid::sphere` `echoes_kernel::solid::torus`

**[Ball joint of a steering rod](src/solids/sphere/ball_joint.rs)** (`sphere_ball_joint`). The ball on the stud can swing and turn in its socket, and nothing else. The socket is a ball taken out of a housing, and the plastic liner is the room between two balls.

- Shows: whole
- Settings: Diameter of the ball 24 to 36 mm; Swing of the stud -20 to 20 deg; Room between ball and liner 0.05 to 0.5 mm; Cut the socket open on or off
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::cone` `echoes_kernel::solid::sphere` `echoes_kernel::solid::torus`

**[Model of the molecule of sixty carbon atoms](src/solids/sphere/molecule.rs)** (`sphere_molecule`). A desk model of a round carbon molecule: 60 balls for the atoms and 90 rods for the bonds. The rods are cut back to the surfaces of their two balls, and a last large ball hollows the seat of the stand.

- Shows: whole
- Settings: Distance between two atoms 14 to 26 mm; Size of an atom, in distances 0.2 to 0.4; Size of a rod, in distances 0.05 to 0.15; Stand on or off
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::solid::cone` `echoes_kernel::solid::sphere`

**[Globe cut open](src/solids/sphere/earth_layers.rs)** (`sphere_earth_layers`). A model of the earth with a slice left out. Mantle and outer core are slices of a ball by an angle, each hollowed out by the next. The skin is made of five zones between parallel planes: two of them are caps.

- Shows: a slice or a zone of it
- Settings: Angle of the opening 30 to 180 deg; Latitude of the tropic 10 to 40 deg; Latitude of the polar circle 50 to 80 deg; Tilt of the axis 0 to 30 deg
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::solid::cone` `echoes_kernel::solid::sphere` `echoes_kernel::solid::sphere_part`

**[Rod end with a swivelling ring](src/solids/sphere/rod_end.rs)** (`sphere_rod_end`). A joint at the end of a push rod. The ring inside is a zone of a ball, the part between two parallel planes, with a bore for a bolt. So it can lean in its socket to every side and still carries.

- Shows: a slice or a zone of it
- Settings: Lean of the ring 0 to 14 deg; Radius of the ball 18 to 24 mm; Width of the ring 18 to 24 mm; Radius of the bore 6 to 11 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::intersect` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::half_space` `echoes_kernel::solid::sphere` `echoes_kernel::solid::sphere_part`

### Ring (`torus`)

Makes a ring with a round cross-section from its axis and two radii: that of the circle and that of the tube. It is the shape of seals, rims and lifting eyes, and a slice of it is the bend of a pipe.

- Built: whole; a slice of it; a part of its tube

**[Steering wheel](src/solids/torus/steering_wheel.rs)** (`torus_steering_wheel`). A wheel with a leather rim, tapered spokes and a horn button. The rim is one ring. The spokes are trimmed where they meet it, and a small brass ring lies on the button.

- Shows: whole
- Settings: Diameter of the rim 320 to 420 mm; Thickness of the rim 24 to 40 mm; Spokes 2 to 5; Depth of the hub below the rim 30 to 100 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::cone` `echoes_kernel::solid::torus`

**[Hydraulic cylinder with seal rings](src/solids/torus/cylinder_seals.rs)** (`torus_cylinder_seals`). A hydraulic cylinder in section. Round seal rings lie in grooves: two in the piston, one in the head and a thin wiper at its mouth. At both ends a thick ring is the eye by which the cylinder is mounted.

- Shows: whole
- Settings: How far the rod is out 0 to 90 mm; Diameter of the piston 50 to 70 mm; Thickness of the seal cord 4 to 7 mm; Cut the front half away on or off
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::solid::cone` `echoes_kernel::solid::torus`

**[Gyroscope](src/solids/torus/gyroscope.rs)** (`torus_gyroscope`). A wheel that may tumble every way: three rings, one inside the next, hang on pins that cross at right angles. All rings, and the heavy rim of the wheel, are rings of the kernel.

- Shows: whole
- Settings: Turn of the first ring -90 to 90 deg; Tilt of the second ring -90 to 90 deg; Thickness of the rings 6 to 9 mm; Thickness of the rim of the wheel 9 to 17 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::cone` `echoes_kernel::solid::torus`

**[Tap with a swan neck](src/solids/torus/swan_neck_tap.rs)** (`torus_swan_neck_tap`). The bend of the pipe is a ring of which only a slice is made, hollowed out by a thinner slice of the same angle. The rosette is a disc with the rim of a ring, and the collar above it a hub with the groove of a ring.

- Shows: a slice of it; a part of its tube
- Settings: Angle of the bend 90 to 215 deg; Radius of the bend 34 to 60 mm; Radius of the pipe 7 to 12 mm; Height of the straight pipe 100 to 150 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::intersect` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::cone` `echoes_kernel::solid::half_space` `echoes_kernel::solid::sphere` `echoes_kernel::solid::torus_part` `echoes_kernel::solid::torus_slice`

### Elliptical cylinder and cone (`elliptical`)

Makes a bar with an oval cross-section: an ellipse with a long and a short radius, pushed straight along its axis. With another size at its upper end it is an elliptical cone, which may end in a tip.

- Built: elliptical cylinder; elliptical cone

**[Oval tin of pastilles](src/solids/elliptical/oval_tin.rs)** (`elliptical_oval_tin`). A small oval tin with a lid that slides over its rim. The tin is an elliptical cylinder with a smaller one taken out, and so is the lid. The pastilles inside are flat elliptical cylinders too.

- Shows: elliptical cylinder
- Settings: Length of the tin 100 to 170 mm; Width of the tin 64 to 100 mm; Height of the tin 22 to 45 mm; How high the lid is lifted 0 to 80 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::solid::extrude`

**[Oval bar stool](src/solids/elliptical/stool.rs)** (`elliptical_stool`). A stool in which everything round is oval. Seat and cushion are flat elliptical cylinders. The legs are elliptical cylinders set aslant, cut off level at the floor and under the seat.

- Shows: elliptical cylinder
- Settings: Height under the seat 420 to 620 mm; Slant of the legs 0 to 14 deg; Length of the seat 340 to 480 mm; Width of the seat 250 to 340 mm; Height of the foot rails 100 to 250 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::solid::extrude`

**[Oval rolling wheels](src/solids/elliptical/oval_wheels.rs)** (`elliptical_oval_wheels`). Two equal elliptical wheels, each on a pin in one focus of its ellipse. They touch on the line between the pins wherever the first one stands, so it can drive the second one by rolling alone.

- Shows: elliptical cylinder
- Settings: Turn of the first wheel 0 to 360 deg; Short radius, in long radii 0.65 to 0.9; Long radius of a wheel 45 to 75 mm; Thickness of the wheels 8 to 22 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::solid::cone` `echoes_kernel::solid::extrude`

**[Oval wash tub with a jug](src/solids/elliptical/wash_tub.rs)** (`elliptical_wash_tub`). The wall of the tub is a cone over an ellipse, hollowed out by a second one, and the water in it is a third. The jug is made of two such cones: one opens upwards, and the one above it closes.

- Shows: elliptical cone
- Settings: Long radius at the floor 120 to 180 mm; How much wider the top is 0 to 70 mm; Short radius as a part of the long one 0.5 to 1; Filling with water 0.2 to 0.9
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::solid::elliptical_cone` `echoes_kernel::solid::torus_slice`

### Half space (`half_space`)

Divides a body with an endless flat plane. Everything behind the plane and everything in front of it become bodies of their own. The half space itself can be a body too, which other bodies are cut with.

- Built: as a knife that divides a body; as a body of its own in a cut

**[Garden sundial](src/solids/half_space/sundial.rs)** (`half_space_sundial`). A sundial that lies parallel to the equator. A round stone column is cut with one plane, at the slant that the place on earth asks for. The cut face carries the hour lines, and the rod stands square on it.

- Shows: as a knife that divides a body
- Settings: Latitude of the place 30 to 65 deg; Radius of the column 60 to 100 mm; Height of the middle of the face 130 to 240 mm; Length of the rod 50 to 130 mm
- Calls: `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::cone` `echoes_kernel::solid::cuboid` `echoes_kernel::solid::sphere` `echoes_kernel::split::split` `echoes_kernel::surface::sew`

**[Emerald in step cut](src/solids/half_space/emerald.rs)** (`half_space_emerald`). A raw block becomes a gem by nothing but flat cuts, as on a cutter's wheel. Every facet is one plane: what lies in front of it falls away. The rows of long, narrow facets are the step cut of an emerald.

- Shows: as a knife that divides a body
- Settings: Half the length of the gem 34 to 52 mm; Rows of facets above the middle 1 to 3; Rows of facets below the middle 2 to 4; How far the first pieces are drawn away 6 to 30 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::cone` `echoes_kernel::solid::cuboid` `echoes_kernel::split::split` `echoes_kernel::surface::sew`

**[Sliced loaf of bread](src/solids/half_space/loaf.rs)** (`half_space_loaf`). A loaf from a tin, cut into slices with flat planes, straight or on the slant. The crust and the soft inside are two bodies, and each plane divides both, so every slice shows its crust as a ring.

- Shows: as a knife that divides a body
- Settings: Slices cut off 2 to 6; Thickness of a slice 10 to 18 mm; Slant of the cut 0 to 40 deg; Gap between the slices 12 to 40 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::intersect` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::split::split` `echoes_kernel::surface::sew`

**[Vacuum flask cut open](src/solids/half_space/thermos.rs)** (`half_space_thermos`). Everything below a level plane is a body of its own here. The tea is what the room of the flask has in common with it, so it stays level however the flask leans. A second half space opens flask, cup and tea at once.

- Shows: as a body of its own in a cut
- Settings: Lean of the flask 0 to 60 deg; Height of the tea below the mouth 0.2 to 0.95; Cut before the middle 0 to 25 mm; Length of the straight wall 130 to 200 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::intersect` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::solid::cone` `echoes_kernel::solid::cone_slice` `echoes_kernel::solid::half_space`

### Body from flat faces (`polyhedron`)

Makes a body from flat faces, each given by its corners. Faces that share their corners close up into one solid; a face can have holes.

- Built: corners and faces given; from a table of heights; from the grey values of a picture

**[Brilliant-cut diamond in a claw ring](src/solids/polyhedron/diamond.rs)** (`polyhedron_diamond`). The classic round brilliant: table, eight star facets, eight kites, sixteen small facets to the girdle and twenty-four below it. Each facet is a face given by its corners, and sewn together they are one solid stone.

- Shows: corners and faces given
- Settings: Width of the table, as a share of the stone 0.45 to 0.65; Slope of the facets above the girdle 28 to 40 deg; Slope of the facets below the girdle 38 to 45 deg; Thickness of the girdle 1 to 4 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::cone` `echoes_kernel::solid::pipe` `echoes_kernel::solid::torus` `echoes_kernel::surface::sew` `echoes_kernel::topology`

**[Geodesic glass house](src/solids/polyhedron/dome.rs)** (`polyhedron_dome`). A dome of triangles on a ring. The whole frame is one sewn solid: every triangle is a face with a triangle hole, once outside and once inside, and narrow faces line the holes. The panes and the plants are sewn too.

- Shows: corners and faces given
- Settings: Triangles along each edge 2 to 5; Radius of the dome 150 to 250 mm; Width of the struts, as a share of a triangle 0.1 to 0.3; Depth of the frame 4 to 14 mm
- Calls: `echoes_kernel::measure` `echoes_kernel::surface::sew`

**[Low-poly fox](src/solids/polyhedron/fox.rs)** (`polyhedron_fox`). A figure in the style of folded paper. Body, neck, head, legs, ears and tail are each given by rings of corners; flat triangles between the rings are sewn into solids. Chest, tail tip and paws get their colours.

- Shows: corners and faces given
- Settings: Turn of the head towards you -10 to 55 deg; Lift of the tail 0 to 50 deg; Height of the ears 16 to 34 mm; Width of the body 0.8 to 1.25
- Calls: `echoes_kernel::cut` `echoes_kernel::intersect` `echoes_kernel::join` `echoes_kernel::measure`

**[Mountain relief model](src/solids/polyhedron/heights_relief.rs)** (`polyhedron_heights_relief`). A landscape as a table of heights: a mountain with two summits, a ridge and a lake in a hollow. The body is made as OpenSCAD makes one from a table: four flat triangles in every cell, upright walls and a flat floor.

- Shows: from a table of heights
- Settings: Height of the main summit above the plain 12 to 32 mm; Cells along the long side 20 to 48; Level of the lake 5 to 8 mm
- Calls: `echoes_kernel::common` `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::solid::heights_facets`

**[Lithophane of a sailing boat](src/solids/polyhedron/heights_lithophane.rs)** (`polyhedron_heights_lithophane`). A picture of a boat before hills, computed dot by dot, turned into a table of heights: white becomes thin, black thick. Held against the light, the plate shows the picture. It stands in a wooden frame.

- Shows: from the grey values of a picture
- Settings: Dots across the picture 60 to 120; Height from white to black 1.4 to 3 mm; Thick where the picture is dark on or off
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::heights_facets` `echoes_kernel::solid::picture_heights` `echoes_kernel::turn`

### Body from curved faces (`from_faces`)

Makes a body from single faces, each a piece of a plane or a curved surface with its borders: from the faces of a file, or from loose faces that are sewn together.

- Built: from the exact faces and edges of a file; from single faces with outlines, sewn within a limit; faces whose borders are divided differently: a circle beside two halves of one; several shells from one heap of faces, with cavities; a face over almost all of a sphere, a face around both tips of a surface; smooth surface through a table of heights

**[Vacuum flask, cut open](src/solids/from_faces/flask.rs)** (`from_faces_flask`). A steel bottle with a double wall. The empty space between the walls keeps the tea hot. All faces of bottle, space and cap go in as one heap, in any order; out come two solids, one with a cavity.

- Shows: several shells from one heap of faces, with cavities
- Settings: Radius of the bottle 36 to 50 mm; Height of the straight part 110 to 180 mm; Width of the empty space 4 to 8 mm; Thickness of the steel 2 to 4 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::file::faces::sew` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::split::partition::from_heap` `echoes_kernel::surface::stitch_pieces` `echoes_kernel::topology`

**[Welded storage tank](src/solids/from_faces/tank.rs)** (`from_faces_tank`). A tank from curved plates. Each course has another number of plates, so the joints are staggered as a welder would want them: a long circle meets several short arcs. Sewing still closes it into one solid.

- Shows: faces whose borders are divided differently: a circle beside two halves of one
- Settings: Courses of plates 2 to 4; Plates in the lowest course 3 to 7; Radius of the tank 60 to 100 mm; Rise of the roof 15 to 45 mm
- Calls: `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::surface::stitch_pieces`

**[Faceted lamp](src/solids/from_faces/lamp.rs)** (`from_faces_lamp`). A lamp shade folded from flat triangles. Every face is drawn alone, with its corners a little off, as if measured by hand. Sewing joins borders that lie within the allowed gap of each other.

- Shows: from single faces with outlines, sewn within a limit
- Settings: Corners of every ring 5 to 10; Allowed gap, in millimetres 0.05 to 1; Width of the shade, as a share 0.8 to 1.3; Height of the shade 100 to 170 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::file::faces::sew` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::sphere` `echoes_kernel::surface::stitch_pieces` `echoes_kernel::topology`

**[Bearing housing read from its file](src/solids/from_faces/housing.rs)** (`from_faces_housing`). A part is written to a STEP file, the way it would be sent to a workshop. The file holds only exact faces and edges. The solid at the front is built again from those, and every face of the file is shown on its own.

- Shows: from the exact faces and edges of a file
- Settings: Bolt holes 3 to 10; Radius of the bore 12 to 24 mm; Height of the neck 20 to 50 mm; Space between the faces 10 to 34 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::file::faces` `echoes_kernel::file::step::bodies` `echoes_kernel::file::step::read` `echoes_kernel::file::step::write` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::cone`

**[Stool with a shaped seat](src/solids/from_faces/heights_seat.rs)** (`from_faces_heights_seat`). A seat hollowed for the two sit bones, with a raised front and back. Its top is one smooth surface of degree 3 through a small table of heights, with a flat floor and upright walls, cut to a rounded outline.

- Shows: smooth surface through a table of heights
- Settings: Depth of the two hollows 4 to 16 mm; Rise at the back 4 to 24 mm; Heights along each side 7 to 13
- Calls: `echoes_kernel::common` `echoes_kernel::measure` `echoes_kernel::solid::heights_smooth`

**[Pierced pendant with a stone](src/solids/from_faces/pendant.rs)** (`from_faces_pendant`). A silver cage shaped like a lemon, with a red stone inside. Its outer skin is a single face that runs around both pointed ends, with all the windows as holes in it; the inner skin is a second such face, and four small faces line every window. All of them are sewn into one solid.

- Shows: a face over almost all of a sphere, a face around both tips of a surface
- Settings: Radius at the widest place 8.5 to 12 mm; Half of the height 14 to 19 mm; Windows in a row 4 to 7; Rows of windows 2 to 3; Thickness of the silver 1 to 1.6 mm
- Calls: `echoes_kernel::examine` `echoes_kernel::file::faces::sew` `echoes_kernel::solid::sphere` `echoes_kernel::solid::torus`

**[Ball valve](src/solids/from_faces/valve.rs)** (`from_faces_valve`). The ball of a tap, bored through and slotted for its stem. What is left of the sphere is one face with three holes; a cylinder lines the bore and three flat faces the slot.

- Shows: a face over almost all of a sphere, a face around both tips of a surface
- Settings: Radius of the ball 10 to 16 mm; Bore, as a share of the ball 0.4 to 0.62; Width of the slot 3 to 5 mm; Turned from open 0 to 90 deg
- Calls: `echoes_kernel::cut` `echoes_kernel::file::faces::sew` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::sphere` `echoes_kernel::surface::stitch_pieces` `echoes_kernel::topology`

### Convex hull (`hull`)

Makes the smallest convex solid around bodies and points, as a sheet of rubber pulled tight around them. Flat faces stay exact; parts of balls, cylinders and cones stay round, and where it runs from one to another they meet without a kink.

- Built: of points and of flat-faced bodies, exact; of round bodies (balls, cylinders), with exact round faces

**[Bell crank of a linkage](src/solids/hull/bell_crank.rs)** (`hull_bell_crank`). A lever that turns a push into a pull at an angle. Each arm is the hull of the pivot boss and the boss of an eye: the sides touch both circles exactly. A second, smaller hull is milled out of each face and leaves a thin web, which saves weight where the arm carries little.

- Shows: of round bodies (balls, cylinders), with exact round faces
- Settings: Length of the first arm 55 to 90 mm; Length of the second arm 45 to 75 mm; Angle between the arms 70 to 140 deg; Radius of the pivot boss 13 to 19 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::solid::hull`

**[Square to round duct transition](src/solids/hull/duct.rs)** (`hull_duct`). A sheet of air duct that changes its cross section. Outside it is the convex hull of a square plate and a disc above it: four flat triangles and four slanted round cones that pass into them without a kink. The inside is the same, a wall's thickness smaller, and both flanges have their screw holes.

- Shows: of points and of flat-faced bodies, exact; of round bodies (balls, cylinders), with exact round faces
- Settings: Side of the square duct 70 to 120 mm; Radius of the round pipe 18 to 32 mm; Height of the transition 45 to 100 mm; Thickness of the wall 1.5 to 4 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::moved` `echoes_kernel::solid::hull`

**[Computer mouse](src/solids/hull/mouse.rs)** (`hull_mouse`). An ergonomic mouse shaped by seven things only: four low discs make the flat foot, three balls the palm and the fingers. The hull spans them with cones and tubes that meet without a kink. A dark base and a light top are cut from it, with a wheel between the two keys.

- Shows: of round bodies (balls, cylinders), with exact round faces
- Settings: Height of the palm 30 to 44 mm; Width 54 to 72 mm; Length 95 to 125 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::intersect` `echoes_kernel::measure` `echoes_kernel::solid::hull` `echoes_kernel::solid::sphere` `echoes_kernel::solid::torus`

**[Ring with a brilliant-cut stone](src/solids/hull/gem_ring.rs)** (`hull_gem_ring`). The stone is nothing but its corners: a flat table, a ring of crown points, a round girdle, the pavilion and a point at the bottom. The hull puts a facet wherever a plane can lie on them. The corners are placed so that all of them stay corners, and the crown and the pavilion add up to the whole stone.

- Shows: of points and of flat-faced bodies, exact
- Settings: Sides of the table 6 to 12; Radius of the stone 4 to 6.5 mm; Size of the table 0.45 to 0.7; Prongs 4 to 6
- Calls: `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::solid::cone` `echoes_kernel::solid::hull` `echoes_kernel::solid::sphere` `echoes_kernel::solid::torus`

### Minkowski sum (`minkowski`)

Moves one body to every point of another and takes all of it. With a ball this grows a body by the radius and rounds every edge and corner; two flat-faced bodies give a body with flat faces, such as a chamfered one or the room that a gripper must not enter. The result is exact.

- Built: of two flat-faced bodies; of a body with a ball (same as an offset with round edges)

**[Handheld remote control](src/solids/minkowski/remote.rs)** (`minkowski_remote`). The stepped core of a remote, a grip, a wider head and a battery hump, summed with a ball. The sum is the core grown by the radius with every edge round. The same sum with a ball smaller by the wall is taken out, so the wall is the same everywhere. A cross of two bars summed with a small ball is the direction pad.

- Shows: of a body with a ball (same as an offset with round edges)
- Settings: Radius of the round edges 3.5 to 6.5 mm; Wall 1.2 to 2.4 mm; Rows of keys 2 to 4; How far the top is lifted 0 to 45 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::intersect` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::minkowski` `echoes_kernel::solid::sphere`

**[Star hand knob](src/solids/minkowski/knob.rs)** (`minkowski_knob`). A star with flat sides is summed with a ball, which rounds every edge and tip so that it lies well in the hand. A hub is joined under it, and a hole for a screw with a pocket for its hex head is cut through.

- Shows: of a body with a ball (same as an offset with round edges)
- Settings: Lobes 4 to 7; Radius of the tips of the star 26 to 40 mm; Radius of the ball 2 to 7 mm; Diameter of the screw 5 to 10 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::minkowski` `echoes_kernel::solid::sphere`

**[Faceted plant pot with saucer](src/solids/minkowski/planter.rs)** (`minkowski_planter`). A prism with a wider rim is summed with a small octahedron: the sum of two flat bodies has a chamfer on every edge and is exact, with flat faces only. The pocket for the soil and the drain holes are cut afterwards. The saucer is a flat prism summed the same way.

- Shows: of two flat-faced bodies
- Settings: Sides 4 to 9; Radius of the pot 30 to 55 mm; Height of the pot 45 to 100 mm; Size of the octahedron 1 to 5 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::hull` `echoes_kernel::solid::minkowski`

**[Keep-out room of a robot gripper](src/solids/minkowski/keep_out.rs)** (`minkowski_keep_out`). A gripper moves past a fixture with a wall and a shelf. Its middle must stay outside the sum of the fixture and the box around the gripper: then the gripper never meets the fixture. The path planner needs only to keep one point out of one body.

- Shows: of two flat-faced bodies
- Settings: Gripper along X 16 to 44 mm; Gripper along Y 12 to 32 mm; Gripper along Z 24 to 56 mm; Length of the shelf 45 to 100 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::intersect` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::minkowski`

### Outline carried around another outline (`evolved`)

Carries one cross-section all the way around a flat outline: its x leads away from the outline, its y is up. In the corners the walls meet, so a frame or a moulding comes out closed.

- Built: frame of one cross-section around any flat outline, corners closed

**[Picture frame](src/solids/evolved/picture_frame.rs)** (`evolved_picture_frame`). A wooden frame with a moulded profile: a rounded back, a step, a hollow and a lip that holds the picture. The profile is drawn once and carried around the rectangle of the opening; the four corners come out mitred, as a framer would cut them.

- Shows: frame of one cross-section around any flat outline, corners closed
- Settings: Width of the opening 120 to 260 mm; Height of the opening 90 to 200 mm; Size of the moulding 0.6 to 1.4
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::solid::evolved`

**[House with plinth and cornice](src/solids/evolved/house.rs)** (`evolved_house`). A model of a house with a wing. Its plan is one outline with five outer corners and one inner corner. A heavy plinth is carried around the foot of the walls and a cornice around their top, each from its own cross-section; all six corners close by themselves.

- Shows: frame of one cross-section around any flat outline, corners closed
- Settings: Length of the front 130 to 200 mm; How far the wing sticks out behind 30 to 80 mm; Size of the mouldings 0.6 to 1.4
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::solid::evolved` `echoes_kernel::solid::extrude`

**[Baking tin](src/solids/evolved/baking_tin.rs)** (`evolved_baking_tin`). A tin of thin sheet. The floor is the outline with its round corners; the leaning wall and the rolled rim are one cross-section carried around that outline. Nothing has to be drawn for the corners: the section turns with the arcs.

- Shows: frame of one cross-section around any flat outline, corners closed
- Settings: Width of the floor 110 to 220 mm; Depth of the floor 70 to 140 mm; Radius of the corners 8 to 34 mm; A cake in the tin on or off
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::solid::evolved` `echoes_kernel::solid::extrude`

### Mould around a part (`mould`)

Finds the line along which the two halves of a mould meet on a part, divides a block around the part into those halves, and makes the mould larger by the shrinkage of the material.

- Built: parting lines of a part; block divided into its two halves around a part; parting line and surface that go up and down; along a surface of one's own; larger by the shrinkage, evenly or not

**[Two-part mould for a chess pawn](src/solids/mould/chess_pawn.rs)** (`mould_chess_pawn`). A pawn is cast lying on its side. The step finds the line around it where the two halves of the mould must meet, divides its round faces there, and cuts a block into the two halves.

- Shows: parting lines of a part; block divided into its two halves around a part
- Settings: Radius of the head 9 to 13 mm; Steel around the pawn 8 to 16 mm; Height of the pawn above the mould 20 to 45 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::mould::split_mould` `echoes_kernel::solid::cone` `echoes_kernel::solid::cuboid` `echoes_kernel::solid::revolve`

**[Mould for a grip with a stepped underside](src/solids/mould/grip_pad.rs)** (`mould_grip_pad`). The underside of this grip is lower in the middle than at its ends. The halves of its mould cannot meet in a flat plane: the parting line climbs and falls with the underside, and the parting surface leads it straight out to the sides of the block.

- Shows: parting line and surface that go up and down; parting lines of a part; block divided into its two halves around a part
- Settings: How far the middle lies below the ends 3 to 12 mm; Width of the grip 24 to 40 mm; Height of the grip above the mould 22 to 50 mm
- Calls: `echoes_kernel::intersect` `echoes_kernel::measure` `echoes_kernel::mould::parting_surface` `echoes_kernel::mould::split_mould` `echoes_kernel::solid::cuboid` `echoes_kernel::solid::extrude`

**[Gear and its larger cavity](src/solids/mould/gear_shrink.rs)** (`mould_gear_shrink`). Plastic shrinks while it cools down, so the cavity of a mould is made larger than the gear it casts. The shrinkage can differ between the height and the other two directions. It is shown much larger than for a real plastic.

- Shows: larger by the shrinkage, evenly or not; block divided into its two halves around a part
- Settings: Shrinkage across, in percent 1 to 15; Shrinkage in height, in percent 1 to 30; Number of teeth 9 to 20
- Calls: `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::mould::allow_shrinkage` `echoes_kernel::mould::split_mould` `echoes_kernel::solid::cuboid` `echoes_kernel::topology`

**[Soap mould with a wavy seam](src/solids/mould/soap_bar.rs)** (`mould_soap_bar`). The walls of this soap stand upright, so the halves of its mould may meet at any height. Instead of the flat line that the step would find, a wavy surface of one's own divides the block and gives the soap a wavy seam.

- Shows: along a surface of one's own; block divided into its two halves around a part
- Settings: Height of the waves 2 to 9 mm; Height of the seam above the bottom 11 to 17 mm; Height of the soap above the mould 32 to 55 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::mould::split_mould` `echoes_kernel::solid::cone` `echoes_kernel::solid::cuboid` `echoes_kernel::solid::extrude` `echoes_kernel::split::split_in_two as split`

### Snap hook and its window (`snap`)

Makes a snap hook: an arm that bends aside and springs back behind an edge. It also cuts the window for the catch and works out how much the arm is strained.

- Built: hook with its bending strain; window for the catch of a hook

**[Box with a click-on lid](src/solids/snap/snap_box.rs)** (`snap_snap_box`). A small electronics box that closes without screws. Four hooks hang from the lid. Each bends inwards while the lid goes down and springs out into a window of the box wall. The window is cut by the same step as the hook is made, so both always fit.

- Shows: hook with its bending strain; window for the catch of a hook
- Settings: How high the lid floats 0 to 30 mm; Length of the arm down to the catch 10 to 16 mm; How far the catch stands out 0.8 to 2.4 mm; Thickness of the arm 1.2 to 2.2 mm; Room around the catch 0 to 1 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::intersect` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::plastic::snap_hook` `echoes_kernel::plastic::snap_window`

**[Desk clip for cables](src/solids/snap/cable_clip.rs)** (`snap_cable_clip`). A strip that is screwed to a desk and keeps cables in order. Each cable is pressed down between two hooks. Their catches bend aside, spring back and hold it. The arms are half as thick at the end as at the root, which lets them bend farther. The notes give their strain.

- Shows: hook with its bending strain
- Settings: Diameter of the cables 5 to 9 mm; Number of cables 2 to 5; Thickness of an arm at its root 1.4 to 2.4 mm; How far a catch stands out 0.6 to 1.4 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::plastic::snap_hook`

**[Side-release buckle](src/solids/snap/side_buckle.rs)** (`snap_side_buckle`). The buckle of a backpack strap. Two hooks on the plug bend inwards as it goes into the socket and spring out into two windows. Squeezing the two catches lets the plug go again.

- Shows: hook with its bending strain; window for the catch of a hook
- Settings: How far the plug is out 0 to 40 mm; Length of an arm down to the catch 18 to 28 mm; How far a catch stands out 1.2 to 2.4 mm; Thickness of an arm 1.8 to 3 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::intersect` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::plastic::snap_hook` `echoes_kernel::plastic::snap_window`

### Lip and groove (`lip`)

Raises a narrow strip, the lip, along the rim of one half of a housing and sinks a matching groove into the other, with as much room between them as is asked for. The two halves then close without sliding sideways and without a straight gap.

- Built: lip along a rim; groove for a lip, with clearance

**[Sensor housing in two halves](src/solids/lip/sensor_shell.rs)** (`lip_sensor_shell`). A small housing for a temperature sensor. The lower half has a lip along the inner edge of its rim, the upper half a matching groove. So the halves cannot slide against each other and no straight gap leads inside.

- Shows: lip along a rim; groove for a lip, with clearance
- Settings: Width of the lip 1.2 to 2.4 mm; Height of the lip 1.5 to 4 mm; Lean of the free side 0 to 8 deg; Room beside the lip 0 to 0.5 mm; Room above the lip 0 to 1 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::moved`

**[Oval tin](src/solids/lip/oval_tin.rs)** (`lip_oval_tin`). A tin for pastilles with round ends. The lip runs along the outer edge of the pot and reaches up into a groove of the lid. The groove is made from the same lip, so the two always fit.

- Shows: lip along a rim; groove for a lip, with clearance
- Settings: Length of the tin 60 to 100 mm; Height of the lip 2 to 5 mm; Lean of the free side 0 to 8 deg; Room around the lip 0 to 0.6 mm; Pastilles left 0 to 20
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::moved`

**[Watertight case with a seal](src/solids/lip/sealed_case.rs)** (`lip_sealed_case`). A case for things that must stay dry. A lip runs along the opening of the lower half. The groove of the lid is deeper than the lip is high, and in that room lies a soft seal that the lip presses on.

- Shows: lip along a rim; groove for a lip, with clearance
- Settings: Thickness of the seal 0.8 to 2 mm; Room beside the lip 0.1 to 0.6 mm; Width of the lip 1.6 to 3 mm; How high the seal floats 0 to 25 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved`

### Rest: flat place on a round body (`rest`)

Makes a flat place with any outline on a curved wall: it cuts away what stands above the plane and fills what lies below it. On a thin wall the flat place keeps the thickness of the wall.

- Built: flat place on a round body; flat place on a thin wall, equally thick

**[Motor shaft with a seat for a set screw](src/solids/rest/pulley_shaft.rs)** (`rest_pulley_shaft`). A small motor drives a belt pulley. A round shaft would let the pulley slip, so a flat seat is cut into it. The screw in the pulley presses on the flat and cannot turn around the shaft.

- Shows: flat place on a round body
- Settings: Diameter of the shaft 12 to 20 mm; Depth of the flat 0.5 to 3 mm; Length of the flat 22 to 36 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::plastic::rest` `echoes_kernel::solid::cone` `echoes_kernel::solid::cuboid`

**[Screwdriver handle with places for a label and a button](src/solids/rest/tool_handle.rs)** (`rest_tool_handle`). A round handle gives nothing flat to glue a label on or to seat a button. One rest step makes a flat rectangle, another a flat round spot. Where the plane lies inside the handle the step cuts, where it lies above it the step fills.

- Shows: flat place on a round body
- Settings: Height of the flat over the handle -4 to 1.5 mm; Width of the label place 12 to 28 mm; Height of the label above its place 0 to 25 mm
- Calls: `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::plastic::rest` `echoes_kernel::solid::cone` `echoes_kernel::solid::sphere`

**[Water pipe with a seat for a sensor](src/solids/rest/pipe_seat.rs)** (`rest_pipe_seat`). A temperature sensor needs a flat place to seal against, but the pipe is round and thin. The rest step makes a flat plate over the pipe and joins it with walls of the same thickness, so that the pipe stays equally strong and water reaches up to the sensor.

- Shows: flat place on a thin wall, equally thick
- Settings: Diameter of the pipe 40 to 70 mm; Thickness of the wall 2 to 4 mm; Height of the seat above the pipe 2 to 10 mm; Radius of the seat 11 to 16 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::plastic::rest` `echoes_kernel::solid::cone` `echoes_kernel::solid::cuboid`

### Field of openings (`grille`)

Cuts many equal openings into a wall, only where each one lies wholly inside an outline with a margin. The openings can be round, square, six-sided or slots, in rows that may be shifted or turned.

- Built: round holes in rows; six-sided holes in a round field; square holes, every second row shifted; slots, turned

**[Loudspeaker with its front cover](src/solids/grille/loudspeaker.rs)** (`grille_loudspeaker`). A small loudspeaker box with a bass cone, a treble dome and a sound port. The cover keeps fingers away and lets the sound through: one grille step cuts all its round holes, in straight rows, and leaves a whole rim around them.

- Shows: round holes in rows
- Settings: Diameter of the holes 5 to 12 mm; Material between two holes 2 to 4 mm; Rim without holes 8 to 30 mm; Put the cover on the box on or off
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::plastic::grille` `echoes_kernel::plastic::openings` `echoes_kernel::solid::cone` `echoes_kernel::solid::cuboid` `echoes_kernel::solid::sphere` `echoes_kernel::solid::torus`

**[Honeycomb fan guard](src/solids/grille/fan_guard.rs)** (`grille_fan_guard`). A square plate that is screwed in front of a cooling fan. Six-sided holes in a honeycomb let the air through but no finger. One grille step cuts them all into a round field with a whole badge in the middle.

- Shows: six-sided holes in a round field
- Settings: Width of a hole 6 to 14 mm; Web between the holes 1 to 3 mm; Radius of the middle badge 8 to 25 mm; Screw the guard to the fan on or off
- Calls: `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::plastic::grille` `echoes_kernel::plastic::openings` `echoes_kernel::solid::cone` `echoes_kernel::solid::extrude` `echoes_kernel::turn`

**[Air inlet of a room air cleaner](src/solids/grille/air_cleaner.rs)** (`grille_air_cleaner`). A standing air cleaner draws air through its front onto a folded filter. The front plate has a field of long slots, all set at a slant: they hide the filter from a straight look and still let much air in.

- Shows: slots, turned
- Settings: Turn of the slots 0 to 90 deg; Length of a slot 20 to 60 mm; Width of a slot 4 to 8 mm; Hang the front in on or off
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::plastic::grille` `echoes_kernel::plastic::openings`

**[Floor drain of a shower](src/solids/grille/floor_drain.rs)** (`grille_floor_drain`). A steel grate on a drain pot with a sideways outlet pipe. The grate has square holes, every second row moved by half a step, so that no long weak line runs across it and a heel finds no slot.

- Shows: square holes, every second row shifted
- Settings: Side of a square hole 5 to 14 mm; Width of the bars 2 to 5 mm; Rim without holes 6 to 20 mm; Height of the grate above the pot 0 to 90 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::plastic::grille` `echoes_kernel::plastic::openings` `echoes_kernel::solid::cone`

### Change the shape of a body (`deform`)

Changes the shape of a finished body as a whole: bends it around an axis, twists it, makes it narrower or longer between two heights, pulls it with a net of points, or lays it around a face. Flat and round faces stay exact where that is possible; the others keep within a distance that is asked for.

- Built: bend around an axis; twist; taper; stretch a middle part; move with a net of control points; lay a flat relief around a face

**[Saddle clamp for a pipe](src/solids/deform/clamp.rs)** (`deform_clamp`). A strap of sheet steel with holes is cut flat and then bent three times: up at the first foot, over the pipe in a half circle, and out again at the second foot. Holes in the bent part bend with it.

- Shows: bend around an axis
- Settings: Diameter of the pipe 26 to 48 mm; Thickness of the strap 1.5 to 3 mm; Width of the strap 18 to 30 mm; Holes over the pipe 0 to 5
- Calls: `echoes_kernel::cut` `echoes_kernel::deform::bend` `echoes_kernel::measure` `echoes_kernel::moved`

**[Twisted garden gate](src/solids/deform/gate.rs)** (`deform_gate`). The bars of a wrought gate are square steel rods, twisted while hot in their middle part. A twist only turns each cross-section, so a bar keeps its volume, and its two ends stay square to the rails.

- Shows: twist
- Settings: Quarter turns 2 to 6; Length of the twisted part 160 to 300 mm; Side of the square bars 9 to 14 mm; Bars 3 to 7
- Calls: `echoes_kernel::cut` `echoes_kernel::deform::twist` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::cone` `echoes_kernel::solid::sphere`

**[Connecting rods of two lengths](src/solids/deform/rods.rs)** (`deform_rods`). An engine with a longer stroke needs a longer connecting rod with the same two bearings. Only the middle of the shank is stretched: both eyes, their bores and their bolts stay exactly as they are and move apart.

- Shows: stretch a middle part
- Settings: Length of the middle part 0.5 to 2.2; Holes in the middle part 0 to 3; Length of the part that is stretched 20 to 36 mm; Colour the part that is stretched on or off
- Calls: `echoes_kernel::common` `echoes_kernel::cut` `echoes_kernel::deform::stretch` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved`

**[Cooling fan with twisted blades](src/solids/deform/fan.rs)** (`deform_fan`). Each blade begins as a flat plate. A taper makes it narrower towards the tip, and a twist turns its cross-sections more and more from the hub outwards, because the tip moves faster through the air than the root.

- Shows: taper; twist
- Settings: Twist from root to tip 15 to 55 deg; Width of the tip beside the root 0.45 to 1; Blades 5 to 9; Angle of the blade at the root 30 to 50 deg
- Calls: `echoes_kernel::cut` `echoes_kernel::deform::taper` `echoes_kernel::deform::twist` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::turn`

**[Pressed metal seat](src/solids/deform/seat.rs)** (`deform_seat`). A seat of the kind that old farm machines have. It begins as a flat sheet with drain holes. A net of control points around it is pulled up at the back and the sides and down in the middle, and the sheet follows.

- Shows: move with a net of control points
- Settings: Height of the back 60 to 130 mm; Depth of the hollow 15 to 42 mm; Height of the sides 20 to 60 mm; The net of control points on or off
- Calls: `echoes_kernel::cut` `echoes_kernel::deform::reshape` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::turn`

**[Flower pot with a frieze](src/solids/deform/pot.rs)** (`deform_pot`). A band of ornament is drawn flat, then laid around the wall of a pot. On a cone or a cylinder, laying around is the reverse of unrolling, so nothing in the ornament is stretched.

- Shows: lay a flat relief around a face
- Settings: Lean of the wall 0 to 14 deg; Pieces around the pot 8 to 12; Height of the relief 1 to 3 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::deform::wrap` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::cone` `echoes_kernel::topology` `echoes_kernel::turn`

## Rounding, bevelling, hollowing

### Round edges (`fillet`)

Rolls a ball along the edges that you choose and makes them round: outer edges lose material, inner ones get some. The radius can be the same everywhere or change on the way.

- Built: straight edge between flat faces, outer; straight edge, inner (adds material); straight edge beside bent faces; circle: rim of a pin or hole; ellipse, or edge between two round faces; spline edge; chain of edges that go on into each other; two roundings that meet in a mitre; corner of three, same radius, ball; outer edge that goes on as an inner one, both rounded flat; corner of three with different radii; corner of three beside a round face, or with a very sharp angle; corner of three as a soft patch (setback); one rounding that ends in a corner of four or more faces; radius that changes along the edge: two ends, several places; as wide as a given chord instead of a radius; same bend as the neighbours (G2); different radii on edges that go on into each other; radius larger than that of the corner around which it runs; rounding wide enough to cover a whole face beside it, or a hole in it; the ball runs into another part of the body, over a corner of it or into a narrow hollow; end where one face beside the edge goes on into another, or in a face along the edge; beside an almost flat cone, or a face that turns or bends away along the edge; arc whose rounding ends in a slanted face; edges that branch; chain that is outer in one part and inner in another; edge that is almost smooth or almost a knife; without the edges that go on from it (tangent chain switched off)

**[Cast bearing bracket](src/edges/fillet/bracket.rs)** (`fillet_bracket`). A bracket that carries a shaft. Molten metal does not flow into sharp corners, and a sharp inner corner cracks under load, so nearly every edge of a casting is round. At outer edges the rounding takes material away, at inner ones it adds some.

- Shows: straight edge between flat faces, outer; straight edge, inner (adds material); circle: rim of a pin or hole; chain of edges that go on into each other; corner of three, same radius, ball; corner of three with different radii
- Settings: Radius of the outer edges 0.5 to 2 mm; Radius of the inner edges 1 to 4 mm; Radius of the upright edges of the foot 2 to 10 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::edge::fillet` `echoes_kernel::edge::tangent_chain` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::topology`

**[Game controller](src/edges/fillet/controller.rs)** (`fillet_controller`). A controller for two hands. Its outline is one free curve, and a ball that rolls along it makes the housing soft: along the upper edge with a radius that grows towards the grips, along the lower one with the same radius everywhere. The sticks, the buttons and the cross get round edges, too.

- Shows: spline edge; radius that changes along the edge: two ends, several places; two roundings that meet in a mitre; circle: rim of a pin or hole
- Settings: Radius of the upper edge at the grips 3 to 9 mm; Radius of the upper edge between them 2 to 6 mm; Radius of the lower edge 2 to 9 mm; Radius of the buttons and the cross 0.4 to 1.5 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::edge::fillet` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::topology`

**[Soap dish](src/edges/fillet/soap_dish.rs)** (`fillet_soap_dish`). A dish that is easy to clean. Its bowl is an oval pocket with a flat floor and an upright wall; only the large rounding between them makes it a bowl from which all water runs to the drain. The rim is an ellipse, too, and the outer lower edge is rounder than the corners around which it runs.

- Shows: ellipse, or edge between two round faces; radius larger than that of the corner around which it runs; circle: rim of a pin or hole; chain of edges that go on into each other
- Settings: Radius between floor and wall of the bowl 2 to 15 mm; Radius of the rims 0.5 to 2.5 mm; Radius of the outer lower edge 3 to 18 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::turn`

**[Cross handle of a tap](src/edges/fillet/cross_handle.rs)** (`fillet_cross_handle`). A handle that one turns with wet hands. Where the round arms leave the round hub, the edge is a curve in space, and the ball follows it. The rim on top is a wave: its radius grows and shrinks four times on the way around. The two flat sides for a wrench have soft edges where they meet the round collar.

- Shows: ellipse, or edge between two round faces; straight edge beside bent faces; radius that changes along the edge: two ends, several places; circle: rim of a pin or hole
- Settings: Radius between hub and arms 1 to 6 mm; Largest radius of the rim 2 to 8 mm; Radius beside the flat sides 0.5 to 3 mm; Length of the arms 34 to 50 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::edge::fillet` `echoes_kernel::join` `echoes_kernel::solid::sphere` `echoes_kernel::topology`

**[Dial with a pointer](src/edges/fillet/dial.rs)** (`fillet_dial`). The dial of a timer. Its rim rises like a flat cone, and the pointer sticks out of it, level with the lower end of the cone. So the edge around the dial is an outer one nearly everywhere, but along the pointer it is an inner one. One rounding takes both: it removes material on the way and adds some at the pointer.

- Shows: outer edge that goes on as an inner one, both rounded flat; circle: rim of a pin or hole; corner of three with different radii
- Settings: Radius of the edge around the dial 1 to 6 mm; Radius of the upright edges of the grip 2 to 7 mm; Width of the pointer 8 to 16 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::moved` `echoes_kernel::solid::cone`

**[Lid with a finger grip](src/edges/fillet/tab_lid.rs)** (`fillet_tab_lid`). The lid of a box, with a grip that reaches over its rim so that a finger can lift it. The edge around the grip is an inner one on the lid and down its side. Below the rim it becomes an outer one, because there is nothing under the grip but air. One rounding goes along the whole chain.

- Shows: chain that is outer in one part and inner in another; chain of edges that go on into each other; straight edge, inner (adds material)
- Settings: Radius around the grip 0.5 to 3 mm; Radius at the rim of the lid 1 to 6 mm; How far the grip hangs over 10 to 18 mm
- Calls: `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved`

**[Pen stand with roundings of one width](src/edges/fillet/pen_stand.rs)** (`fillet_pen_stand`). A stand for pens whose five upright edges have angles from 40 to 160 degrees. With one radius a sharp corner gets a broad rounding and a flat one hardly any. Given as a chord, the width, all five look equally wide, and the radius is worked out for each edge.

- Shows: as wide as a given chord instead of a radius
- Settings: Width of the roundings, as a chord 3 to 10 mm; Height of the stand 24 to 45 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::edge::fillet` `echoes_kernel::measure` `echoes_kernel::topology`

**[Keyboard wrist rest](src/edges/fillet/wrist_rest.rs)** (`fillet_wrist_rest`). A wooden rest for the wrists. Only its front edge, where the hands lie, shall be soft; the rounded corners stay crisp. The top edge goes on from the front into the corners without a kink, so the usual choice would take all of it. With the tangent chain switched off the rounding takes the named edge only and ends flat.

- Shows: without the edges that go on from it (tangent chain switched off)
- Settings: Radius of the rounding 6 to 14 mm; Radius of the corners of the board 15 to 30 mm; Thickness of the board 18 to 28 mm
- Calls: `echoes_kernel::edge::fillet` `echoes_kernel::edge::tangent_chain` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::topology`

**[Mouthpiece of a recorder](src/edges/fillet/recorder.rs)** (`fillet_recorder`). The head joint of a recorder. The player takes the beak between the lips: it is a round bar that was ground aslant, so only an arc of its rim is left. That arc is made round. The rounding does not stop short of the slanted face: it runs into it and ends there, as if the rim had been rounded before the beak was ground.

- Shows: arc whose rounding ends in a slanted face
- Settings: Radius of the lip 0.5 to 2.5 mm; Slant of the beak 35 to 62 deg; Where the slanted cut meets the end, behind the middle -2 to 5 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::turn`

**[Garden fence with pointed posts](src/edges/fillet/fence.rs)** (`fillet_fence`). Two posts and some pickets of a garden fence. Each is a square bar whose end is sawn to a point with four faces. The upright edges are made round, so that nobody gets a splinter. At the top each of them runs into a corner where four faces meet: two sides and two slopes of the point. The rounding goes on into that corner and ends on both slopes.

- Shows: one rounding that ends in a corner of four or more faces
- Settings: Radius of the edges of the posts 3 to 12 mm; Radius of the edges of the pickets 2 to 7 mm; Height of the points of the posts 16 to 50 mm; Pickets between the posts 2 to 5
- Calls: `echoes_kernel::intersect` `echoes_kernel::measure` `echoes_kernel::moved`

**[Lever handle of a door](src/edges/fillet/lever.rs)** (`fillet_lever`). The handle of a door. Where the hand lies, the two side faces lean inwards under it, so that the fingers find a hold, and the upper edges are very round. Near the neck the sides stand upright and the edges are slim. Each upper edge is one straight line with one face beside it here and another one there, and it takes two radii. Both roundings end flat where they meet: a small step that one can feel.

- Shows: different radii on edges that go on into each other; end where one face beside the edge goes on into another, or in a face along the edge
- Settings: Radius near the neck 1 to 2.5 mm; Radius where the hand lies 3.5 to 6 mm; How far the sides go in under the grip 2 to 6 mm; Where the grip begins 25 to 60 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::turn`

**[Wedge of cheese](src/edges/fillet/cheese.rs)** (`fillet_cheese`). A wedge cut from a round cheese, on a small board. Its tip is very sharp and its back is the round rind. All nine edges get the same radius. Where three of them meet, a ball of this radius comes to rest and leaves a part of its surface: at the two sharp corners of the tip and at the four corners beside the rind.

- Shows: corner of three beside a round face, or with a very sharp angle
- Settings: Angle of the tip 15 to 50 deg; Radius of all edges 1.5 to 6 mm; Height of the wedge 24 to 44 mm; Holes of the cheese on or off
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::sphere`

**[Power bank with soft corners](src/edges/fillet/power_bank.rs)** (`fillet_power_bank`). The case of a power bank. Its long edges, its short edges and its upright edges get three different radii. Where three of them meet, no ball would fit all three: a soft patch takes its place. It begins at a distance from the corner, the setback, and goes over into the three roundings and the three flat faces without a kink. The bottom stays sharp, so that it stands well.

- Shows: corner of three as a soft patch (setback)
- Settings: Radius of the long edges 3 to 6 mm; Radius of the short edges 3.5 to 7 mm; Radius of the upright edges 7 to 10 mm; Setback beyond where the other two roundings cross 2 to 6 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::edge::fillet_soft` `echoes_kernel::intersect` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::topology`

**[Remote control with a smooth rim](src/edges/fillet/remote.rs)** (`fillet_remote`). Two cases of a remote control. The rim of the upper face, straight lines and arcs that go on into each other, is rounded on both. On the left one the rounding has the same bend as its neighbours where it meets them: light runs over it without a sharp line. On the right one it is the ordinary arc of a circle, whose bend begins all at once.

- Shows: same bend as the neighbours (G2)
- Settings: Radius of the rounding 2 to 6.5 mm; Radius of the corners in the outline 8 to 22 mm; Height of the case 12 to 22 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::edge::fillet` `echoes_kernel::intersect` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::topology`

**[Clamping bar with a soft front](src/edges/fillet/stop_bar.rs)** (`fillet_stop_bar`). The bar of a bench vice stop. The front edge is rounded so widely that a hand lies on it, although two screw holes, a dowel pin and the end stop stand in the way. The ball rolls as if they were not there, and they stay as they were: the holes open into the round face, the pin and the stop grow out of it.

- Shows: rounding wide enough to cover a whole face beside it, or a hole in it; the ball runs into another part of the body, over a corner of it or into a narrow hollow
- Settings: Radius of the front edge 8 to 14 mm; Holes from the front edge 5 to 9 mm; Diameter of the dowel pin 6 to 10 mm; End stop behind the front face 3 to 6 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved`

**[Pot lid with a flat cone](src/edges/fillet/pan_lid.rs)** (`fillet_pan_lid`). The lid of a small pot. Its top rises by a few degrees only, so that water runs off and the metal stays stiff. The rim and the foot of the handle boss are rounded, both against this almost flat cone. The rim loses material, the foot of the boss gets some.

- Shows: beside an almost flat cone, or a face that turns or bends away along the edge
- Settings: Slope of the top 1 to 4 deg; Radius at the rim 2 to 5 mm; Radius at the foot of the boss 2 to 6 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::cone`

**[Key tray for the wall](src/edges/fillet/wall_tray.rs)** (`fillet_wall_tray`). A small shelf in the shape of half an ellipse, with a hollow for keys and coins. Everything that a hand touches is round: all edges outside, and inside the floor and the upright corners, so that a coin slides out. Three edges meet in every corner, and one of them is part of an ellipse.

- Shows: edges that branch
- Settings: Radius of the outer edges 2 to 5 mm; Radius in the hollow 3 to 10 mm; Height of the tray 26 to 40 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::moved`

**[Splitting wedge for logs](src/edges/fillet/log_wedge.rs)** (`fillet_log_wedge`). A wedge that is driven into a log. The edge that cuts is thin, and a very small rounding keeps it from breaking out. Behind it the flanks go on with a bend of a few degrees, which a very large radius smooths so that wood does not catch there. Both roundings are at the limits of what an edge can be.

- Shows: edge that is almost smooth or almost a knife
- Settings: Angle of the cutting edge 14 to 25 deg; Bend of the flanks 2 to 7 deg; Radius at the cutting edge 0.5 to 1.5 mm; Radius at the bends 60 to 200 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::moved`

### Round between faces (`fillet_face`)

Rounds faces instead of single edges: a whole face becomes round, a ball lies between two faces over whatever is between them, or a rule says which edges are meant.

- Built: a whole face becomes round (full round); between two faces that do not touch; all edges by a rule: of a face, between faces, all outer or inner ones

**[Heat sink with round fin tips](src/edges/fillet_face/heat_sink.rs)** (`fillet_face_heat_sink`). A finned block that carries heat away from a power part under it. Sharp fin tips cut fingers and break off, so each flat tip becomes one half round: the ball touches both sides of the fin and the tip at once and takes the place of the tip. No radius is given, it follows from the fin.

- Shows: a whole face becomes round (full round)
- Settings: Fins 4 to 9; Width of a fin at the tip 1.5 to 4 mm; Height of the fins 14 to 30 mm; Lean of the outermost fins 0 to 18 deg; Length 30 to 70 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::edge::full_round` `echoes_kernel::measure` `echoes_kernel::topology`

**[Shelf bracket](src/edges/fillet_face/shelf_bracket.rs)** (`fillet_face_shelf_bracket`). A bracket for a shelf, sawn from a profile that has a stepped inner corner and bevels at the other corners. A ball rolls between the two faces beside each of them, which do not touch each other. The steps and bevels go away under it and the corner is one smooth round, as if it had been drawn so.

- Shows: between two faces that do not touch
- Settings: Radius of the inner corner 5 to 12 mm; Radius of the heel 5 to 14 mm; Size of the old bevels and step 1 to 3.5 mm; Width 24 to 50 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::edge::round_between` `echoes_kernel::face::open_face` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::topology`

**[Cast bearing block](src/edges/fillet_face/bearing_block.rs)** (`fillet_face_bearing_block`). A block that holds a shaft, as it comes from the mould. Nobody picks its edges one by one: one rule takes all inner edges, one the edges around one face, and one the edges between two sets of faces. Each rule gets its own radius and its own colour.

- Shows: all edges by a rule: of a face, between faces, all outer or inner ones
- Settings: Radius of all inner edges 1 to 4 mm; Radius around the ring face 0.5 to 2 mm; Radius of the rim of the foot 1 to 5 mm; Diameter of the bore 20 to 32 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::edge::edges_by_rule` `echoes_kernel::edge::fillet` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::topology`

### Bevel edges (`chamfer`)

Cuts a flat or cone-shaped slope along the edges that you choose: outer edges lose material, inner ones get some. The size is one distance, two distances, or a distance and an angle.

- Built: same distance on both sides, straight edge; circle: rim of a pin or hole; two distances; distance and angle; chain of edges that go on into each other; corner of three, flat faces; two bevels that meet in a mitre; along an ellipse or a spline; beside a face that bends away from the edge, beside a flat cone; corner of three with a round face; end at a round wall, along an arc in a slanted face, or in a corner of four or more faces; corner kinds: mitre, soft patch; different sizes on edges that go on into each other

**[Emerald-cut gem in a ring](src/edges/chamfer/emerald.rs)** (`chamfer_emerald`). A gem in the step cut, made only with bevels from a plain block: first the four upright edges, then two flat steps around the top and one deep slope around the bottom. The ring it sits in has bevelled rims too.

- Shows: same distance on both sides, straight edge; circle: rim of a pin or hole; distance and angle; two bevels that meet in a mitre
- Settings: Cut of the four corners 2 to 3 mm; Angle of the first step on top 28 to 42 deg; Angle of the underside 38 to 50 deg; Width of the first step on top 1 to 2 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved`

**[Motor shaft with key and nut](src/edges/chamfer/shaft.rs)** (`chamfer_shaft`). A stepped shaft as it leaves the lathe and the mill. Its outer rims are bevelled so that nobody cuts a hand on them and bearings slide on, the inner corners get a slope that makes them stronger, and the keyway, the key and the nut have their edges broken too.

- Shows: same distance on both sides, straight edge; circle: rim of a pin or hole; distance and angle; chain of edges that go on into each other; two bevels that meet in a mitre
- Settings: Bevel of the outer rims 0.5 to 1 mm; Angle of the lead-in at both ends 15 to 45 deg; Bevel of the keyway 0.5 to 1 mm; Bevel of the nut's flat edges 0.5 to 1.5 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved`

**[Keypad with faceted keys](src/edges/chamfer/keypad.rs)** (`chamfer_keypad`). A small keypad. Every key is a plain block whose eight upper edges are bevelled, so that three bevels meet in each upper corner and a flat triangle closes it. The front edge gets two distances, a long slope for the finger. The plate under the keys has one bevel all around and countersinks for its screws.

- Shows: same distance on both sides, straight edge; circle: rim of a pin or hole; two distances; chain of edges that go on into each other; corner of three, flat faces; two bevels that meet in a mitre
- Settings: Bevel of the key edges 0.5 to 2 mm; Front slope, measured on top 2 to 5 mm; Bevel around the plate 1 to 2.5 mm; Bevel at the screw holes 0.5 to 1.5 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::moved`

**[Oval watch case](src/edges/chamfer/stopwatch.rs)** (`chamfer_stopwatch`). The case of a pocket watch with an elliptical outline. Its outer rims and the rim of the window carry wide bevels, which a polisher would make shine. A bevel along an ellipse is one smooth slope that follows the curve all the way around.

- Shows: along an ellipse or a spline; same distance on both sides, straight edge; distance and angle; circle: rim of a pin or hole
- Settings: Width of the top bevel, measured on the face 1.5 to 3 mm; Angle of the top bevel 30 to 50 deg; Bevel of the window 1 to 2 mm; Half width of the case 17 to 21 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::measure`

**[Split bearing with a conical cover](src/edges/chamfer/bearing.rs)** (`chamfer_bearing`). A half-round bearing cap over a shaft. All its edges are bevelled: straight ones beside the round wall, the arcs of the ends and of the bore, and the corners where three bevels meet, one face of which is round. The cover in front of it is a very flat cone.

- Shows: beside a face that bends away from the edge, beside a flat cone; corner of three with a round face; chain of edges that go on into each other; circle: rim of a pin or hole
- Settings: Bevel of the cap 1 to 2 mm; Rise of the conical cover 2 to 10 deg; Bevel of the cover rim 1 to 1.8 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::hole::hole` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::revolve` `echoes_kernel::topology`

**[Pyramid paperweight with corner samples](src/edges/chamfer/paperweight.rs)** (`chamfer_paperweight`). A pyramid on a plinth whose edges are all bevelled, up to the tip where four bevels meet. The three cubes in front show what can stand in a corner where three bevels meet: a flat face, sharp edges (mitre) or a soft patch that runs smoothly into the bevels.

- Shows: corner kinds: mitre, soft patch; end at a round wall, along an arc in a slanted face, or in a corner of four or more faces; corner of three, flat faces; same distance on both sides, straight edge
- Settings: Plinth corners: 1 flat face, 2 mitre, 3 soft patch 1 to 3; Bevel of the plinth 1.5 to 3.5 mm; Bevel of the pyramid edges 1 to 2 mm; Bevel of the three cubes 2 to 4 mm
- Calls: `echoes_kernel::edge::chamfer_with` `echoes_kernel::measure` `echoes_kernel::solid::pyramid` `echoes_kernel::topology`

**[Latch pull plate](src/edges/chamfer/latch.rs)** (`chamfer_latch`). The pull of a sliding latch. Its straight edges get a large bevel for the fingers, the round corners a small one, and where the two meet a small flat step closes the gap. A finger notch bites into one edge, and the bevel runs up to its round wall. The thumb stop beside it has a slanted back.

- Shows: different sizes on edges that go on into each other; end at a round wall, along an arc in a slanted face, or in a corner of four or more faces; same distance on both sides, straight edge; circle: rim of a pin or hole
- Settings: Bevel of the straight edges 2 to 4 mm; Bevel of the round corners 1 to 1.8 mm; Radius of the finger notch 5 to 10 mm; Bevel of the thumb stop 1 to 3 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::moved`

**[Leaf-shaped box with lid](src/edges/chamfer/leaf_box.rs)** (`chamfer_leaf_box`). A small box whose outline is a leaf: two free curves that meet in two points. The bevels follow the curves and meet in a sharp edge at both points, outside at the rim, inside at the mouth of the pocket, and at the foot of the grip on the lid, where a bevel adds material.

- Shows: along an ellipse or a spline; two bevels that meet in a mitre; two distances
- Settings: Bevel of the outer rim 1 to 2.2 mm; Bevel of the mouth of the pocket 0.5 to 1.6 mm; Height of the bevel at the foot of the grip 1 to 3 mm; How far the leaf bulges to each side 21 to 27 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved`

### Hollow out (`shell`)

Turns a solid into walls of a thickness that you choose. The faces that you take away become openings; without any, the body gets a closed cavity.

- Built: flat faces, one or more openings; round faces: cylinder, cone, ball, ring; spline faces; inwards, outwards, both; a different thickness for single faces; no opening (closed hollow); roundings that vanish inside; faces that vanish inside, corners of four faces that fall apart; round outer edges

**[Bottle](src/edges/shell/bottle.rs)** (`shell_bottle`). A bottle is first drawn and turned as a solid. Then the shell operation hollows it out in one step: the face of the mouth is taken away and all others become a wall of the same thickness. The green bottle is cut open so that you see the wall.

- Shows: flat faces, one or more openings; round faces: cylinder, cone, ball, ring; roundings that vanish inside
- Settings: Thickness of the wall 1.6 to 3 mm; Radius of the shoulder 8 to 18 mm; Height of the straight part 35 to 70 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::face::shell` `echoes_kernel::measure` `echoes_kernel::moved`

**[Hollow fishing float](src/edges/shell/float.rs)** (`shell_float`). A float swims because it is full of air. It is turned as a solid drop and then shelled without any face taken away: what is left is a thin skin around a closed room that no water gets into.

- Shows: round faces: cylinder, cone, ball, ring; inwards, outwards, both; no opening (closed hollow)
- Settings: Thickness of the wall 0.8 to 3 mm; Where the wall goes (to both sides, inwards, outwards); Radius of the lower ball 11 to 19 mm; Radius of the upper ball 4 to 7 mm; Distance between their centres 22 to 45 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::face::shell` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::cuboid` `echoes_kernel::solid::torus` `echoes_kernel::topology`

**[Phone case](src/edges/shell/phone_case.rs)** (`shell_phone_case`). A case that fits a phone to the hair is the phone's own shape, shelled outwards. The screen and the lenses are taken away as openings, and the back gets a thicker wall than the sides, for a fall.

- Shows: flat faces, one or more openings; round faces: cylinder, cone, ball, ring; inwards, outwards, both; a different thickness for single faces
- Settings: Wall at the sides 1 to 2.5 mm; Wall at the back 1.5 to 3 mm; Bevel at the phone's back 1.5 to 3 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::edge::chamfer` `echoes_kernel::face::shell` `echoes_kernel::intersect` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::topology` `echoes_kernel::turn`

**[Wavy flower pot with saucer](src/edges/shell/planter.rs)** (`shell_planter`). A solid with a wavy outline becomes a pot: the top is taken away, the floor gets a thicker wall than the flank. A low solid of the same outline, shelled outwards this time, becomes the saucer that fits under it.

- Shows: flat faces, one or more openings; spline faces; inwards, outwards, both; a different thickness for single faces
- Settings: Thickness of the wall 1.2 to 2.4 mm; Thickness of the floor 2.5 to 6 mm; Depth of the waves 1 to 2.4 mm
- Calls: `echoes_kernel::face::shell` `echoes_kernel::measure` `echoes_kernel::moved`

**[Stone garden lamp](src/edges/shell/stone_lamp.rs)** (`shell_stone_lamp`). A garden lamp of cast stone: a hollow body with bevelled upright edges under a pointed roof. Its walls are thicker than the bevels, so inside they vanish into sharp corners, and the four faces that meet in the roof tip can not meet in one point inside: there they form a short ridge.

- Shows: faces that vanish inside, corners of four faces that fall apart
- Settings: Thickness of the walls 18 to 24 mm; Bevel of the upright edges 5 to 10 mm; Height of the roof 65 to 100 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::face::shell` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::surface::sew` `echoes_kernel::topology`

**[Rubber caps for fence posts](src/edges/shell/post_caps.rs)** (`shell_post_caps`). The head of a square post with a pointed tip is shelled outwards with round corners. Inside, the cap is as sharp as the post and fits on it; outside, every edge is a piece of a cylinder and every corner a piece of a ball, also the tip where four faces meet.

- Shows: round outer edges; inwards, outwards, both
- Settings: Thickness of the rubber 3 to 9 mm; Height of the pointed tip 25 to 70 mm; Width of the post 60 to 90 mm
- Calls: `echoes_kernel::face::shell` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::surface::sew`

### Slant faces (`draft`)

Turns walls of a solid by an angle around a line that stays, so that the part comes out of its mould. The faces beside them follow.

- Built: flat faces around a fixed plane, one angle; cylinders and cones; two angles on both sides of a parting line; with the faces that go on from them; roundings beside a wall that keep their radius; around an edge; round walls, with a plane or a pull at a slope

**[Ice cube tray](src/edges/draft/ice_tray.rs)** (`draft_ice_tray`). Ice grips a wall that stands upright. With a draft every pocket opens towards the top: the walls turn around the line where they meet the top face, so the openings keep their size and the floors get smaller. The round corners go on from the flat walls and lean with them.

- Shows: flat faces around a fixed plane, one angle; with the faces that go on from them
- Settings: Angle of the walls 0 to 14 deg; Depth of the pockets 14 to 24 mm; Radius of the upright corners 6.5 to 10 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::intersect` `echoes_kernel::measure` `echoes_kernel::moved`

**[Cast bearing flange and its mould](src/edges/draft/casting.rs)** (`draft_casting`). A part that is cast in a mould of two halves. The halves meet in one plane, the parting line, and both pull straight away from it, so every wall has to lean towards its own half: one angle above the parting line and another below. The holes get wider away from the line, too.

- Shows: two angles on both sides of a parting line; cylinders and cones; with the faces that go on from them
- Settings: Angle above the parting line 2 to 14 deg; Angle below the parting line 2 to 14 deg; Radius of the upright corners 8 to 20 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::turn`

**[Buckets that stack](src/edges/draft/buckets.rs)** (`draft_buckets`). A round bucket begins as a cylinder whose floor edge is rounded. The draft leans the wall around the rim: the cylinder becomes a cone, and the rounding rolls along it with the same radius. With the inside cut out, the buckets go into one another, which upright walls never could.

- Shows: cylinders and cones; roundings beside a wall that keep their radius
- Settings: Lean of the wall 5 to 12 deg; Radius at the floor 3 to 9 mm; Height 35 to 60 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::edge::fillet` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::cuboid` `echoes_kernel::solid::revolve` `echoes_kernel::topology`

**[Door stop wedge](src/edges/draft/door_stop.rs)** (`draft_door_stop`). A wedge that holds a door open starts as a block. Here the draft has no plane: the top face turns around one of its own edges, the one at the high end, and the faces beside it follow. The wedge gets a hole to hang it up.

- Shows: around an edge
- Settings: Angle of the wedge 6 to 14 deg; Width 25 to 60 mm; Gap under the door 10 to 18 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::face::draft` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::topology`

**[Flue through a sloped roof](src/edges/draft/roof_vent.rs)** (`draft_roof_vent`). A flue pipe stands upright on a roof that slopes. Its foot widens into a collar that keeps the rain out: the round wall is drafted around the plane of the roof, so it narrows evenly from there, although that plane cuts it at a slant.

- Shows: cylinders and cones; round walls, with a plane or a pull at a slope
- Settings: Lean of the wall 4 to 10 deg; Pitch of the roof 15 to 30 deg; Diameter of the pipe at the roof 34 to 44 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::intersect` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::cone`

### Round all edges of a body at once (`round_all`)

Rounds every outer edge and corner of a body in one call, as if a ball had rolled over it inside. Inner edges stay sharp.

- Built: every outer edge and corner, as rolled over by a ball

**[Set of tumbled dice](src/edges/round_all/dice.rs)** (`round_all_dice`). Dice with four, six, eight, ten, twelve and twenty faces for a board game. Sharp dice hurt and land badly, so they are tumbled until every edge and every corner is round. One call does that for a whole die, whether three, four or five faces meet in its corners.

- Shows: every outer edge and corner, as rolled over by a ball
- Settings: Radius of all edges and corners 0.5 to 2.5 mm; Size of the dice 0.85 to 1.3
- Calls: `echoes_kernel::cut` `echoes_kernel::edge::round_all` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::half_space` `echoes_kernel::topology`

**[Wooden building blocks](src/edges/round_all/toy_blocks.rs)** (`round_all_toy_blocks`). Building blocks for small children must not have sharp edges or points. A ball rolls over each of them: straight edges, the rims of the round ones, the curved edges of the arch and even the tip of the cone become round. The flat faces stay where they were, so the blocks still stand and stack.

- Shows: every outer edge and corner, as rolled over by a ball
- Settings: Radius of all edges and corners 1 to 3.5 mm; Edge of the cube 24 to 36 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::edge::round_all` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::cone` `echoes_kernel::topology`

**[Hexagon dumbbell](src/edges/round_all/dumbbell.rs)** (`round_all_dumbbell`). A dumbbell with heads of six sides, so that it does not roll away. All edges of the heads are rounded so that they neither cut the hand nor the floor. The edge where the handle enters a head is an inner one: a ball inside the metal does not round it, and it stays as it was.

- Shows: every outer edge and corner, as rolled over by a ball
- Settings: Radius of all edges and corners 1 to 4 mm; Width of a head across its flats 36 to 50 mm; Diameter of the handle 18 to 26 mm
- Calls: `echoes_kernel::edge::round_all` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::topology`

## Joining and cutting

### Join, cut, intersect (`boolean`)

Adds bodies to each other, takes some away from others, or keeps only what they have in common. Solids and surfaces, one tool or many at once.

- Built: join, flat faces; cut, flat faces; intersect, flat faces; join, round faces; cut, round faces; intersect, round faces; join, spline faces; cut, spline faces; intersect, spline faces; faces that lie on each other; round faces that touch or share a surface; many tools at once; tool that is kept; hollow bodies, bodies that fall apart; slivers thinner than about 0.00001 mm in single places; surface bodies with each other and with solids; join, two or many bodies; cut, by one or many bodies; intersect, two or many bodies; cut, several bodies at once; nearness given by the user; which face came from which; bodies that touch in a line or a point

**[Game die](src/booleans/boolean/die.rs)** (`boolean_die`). A die is what a cube and a ball have in common: the ball takes the sharp corners off. Then all 21 pips are cut out in one step. The three small bodies behind it show the three ways to put the same cube and ball together: joined, cut and intersected.

- Shows: join, flat faces; cut, flat faces; intersect, flat faces; join, round faces; cut, round faces; intersect, round faces; many tools at once; which face came from which; tool that is kept
- Settings: Radius of the ball 25.5 to 28 mm; Radius of a pip 2.5 to 4 mm; Depth of the pips 1 to 2.5 mm; Colour the faces by their origin on or off
- Calls: `echoes_kernel::cut` `echoes_kernel::intersect` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::origin::origins` `echoes_kernel::solid::sphere` `echoes_kernel::split::partition::faces_alone` `echoes_kernel::topology`

**[Small guitar](src/booleans/boolean/guitar.rs)** (`boolean_guitar`). The body of a guitar is the common part of two things: a block with the waisted outline and a lying cylinder that gives it an arched front. The sound holes are cut out of it, the neck and the head are joined to it, and frets and pegs are added all at once.

- Shows: intersect, spline faces; cut, spline faces; join, spline faces; intersect, two or many bodies; cut, flat faces; cut, several bodies at once
- Settings: Radius of the arched front 130 to 300 mm; Half width at the waist 28 to 40 mm; Sound holes (two curved slits, one round hole); Frets 6 to 14
- Calls: `echoes_kernel::cut` `echoes_kernel::cut_each` `echoes_kernel::intersect` `echoes_kernel::join` `echoes_kernel::measure`

**[Pipe tee with flanges](src/booleans/boolean/tee.rs)** (`boolean_tee`). A branch of a pipe line. Two round bars of the same size and three discs are joined to one solid. Then the two bores and all screw holes are cut out of it in one step. The result is hollow, with one wall through which the branch opens into the main pipe.

- Shows: join, round faces; cut, round faces; faces that lie on each other; round faces that touch or share a surface; many tools at once; hollow bodies, bodies that fall apart; join, two or many bodies; cut, by one or many bodies
- Settings: Thickness of the pipe wall 2.5 to 8 mm; Height of the branch 60 to 100 mm; Screw holes in each flange 4 to 8; Diameter of the screw holes 5 to 9 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::pieces` `echoes_kernel::turn`

**[Two vaulted roofs](src/booleans/boolean/vaults.rs)** (`boolean_vaults`). Two half round roofs cross each other on four pillars. What each surface has outside of the other barrel is the groin vault of a church, open to all four sides. What it has inside is the cloister vault, closed all around like a dome on a square. The roofs are surfaces, and the barrels that cut them are solids.

- Shows: surface bodies with each other and with solids; faces that lie on each other; round faces that touch or share a surface; many tools at once; join, two or many bodies
- Settings: Width of the vault 60 to 120 mm; Height of the pillars 25 to 60 mm; Skylights in the groin vault on or off
- Calls: `echoes_kernel::measure` `echoes_kernel::solid::extrude` `echoes_kernel::split::partition::common_sheet` `echoes_kernel::split::partition::cut_sheet` `echoes_kernel::split::partition::join_sheets`

**[Swinging balls](src/booleans/boolean/cradle.rs)** (`boolean_cradle`). The desk toy in which a lifted ball strikes a row of others. The balls touch each other in single points, and a spare rod lies on the base and touches it along a line. Joined, such bodies stay bodies of their own.

- Shows: bodies that touch in a line or a point; join, two or many bodies; join, flat faces; join, round faces; round faces that touch or share a surface
- Settings: How far the end ball is lifted 10 to 45 deg; Balls lifted at the left end 1 to 2; Radius of the balls 9 to 13 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::pieces` `echoes_kernel::solid::sphere` `echoes_kernel::turn`

**[Fork joint with its pin](src/booleans/boolean/clevis.rs)** (`boolean_clevis`). A joint of a linkage. The fork is put together from a foot and two cheeks that miss it by less than a thousandth of a millimetre, as parts from another program often do. Joined with a nearness, they are one body. Then one drill goes through fork and eye at once, and the same drill becomes the pin.

- Shows: nearness given by the user; cut, several bodies at once; tool that is kept; slivers thinner than about 0.00001 mm in single places; join, flat faces; cut, flat faces; cut, round faces
- Settings: Diameter of the pin 8 to 18 mm; Gap of the cheeks, in thousandths of a mm 0.1 to 0.9; Join with a nearness of 0.001 mm on or off
- Calls: `echoes_kernel::cut_each` `echoes_kernel::join` `echoes_kernel::join_near` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::pieces` `echoes_kernel::solid::extrude` `echoes_kernel::topology`

### Divide a body (`split_body`)

Cuts a solid or a surface into parts along a plane, a surface or another solid. Nothing is taken away: every part stays, each as a body of its own.

- Built: by a plane; by a surface that reaches through; by a solid; by a surface that ends inside and is made longer; a surface body by a plane or another surface; by several surfaces that divide it only together

**[Peeled orange](src/booleans/split_body/orange.rs)** (`split_body_orange`). A ball is divided by a smaller ball inside it into peel and flesh. Planes through its axis then cut the flesh into slices and the peel into four flaps. Nothing gets lost: the volumes of the parts add up to the ball.

- Shows: by a solid; by a plane
- Settings: Pairs of slices 3 to 7; Thickness of the peel 2 to 9 mm; How far the peel is folded down 0 to 80 deg; Room between the slices 0.5 to 7 mm
- Calls: `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::sphere` `echoes_kernel::split::split` `echoes_kernel::turn`

**[Casting mould for a pawn](src/booleans/split_body/mould.rs)** (`split_body_mould`). Two halves of a mould that close around a chess pawn. The parting surface is flat around the hollow and steps up at both ends, so that the halves find their place. It can reach through the block, or end inside it: then it goes on in its own shape.

- Shows: by a surface that reaches through; by a surface that ends inside and is made longer
- Settings: Width of the narrow parting surface 30 to 55 mm; Height of the steps 4 to 14 mm; Radius of the pawn's head 9 to 14 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::cone` `echoes_kernel::solid::extrude` `echoes_kernel::solid::sphere` `echoes_kernel::split::split` `echoes_kernel::turn`

**[Jigsaw puzzle](src/booleans/split_body/jigsaw.rs)** (`split_body_jigsaw`). A board is cut into puzzle pieces. Every side between two pieces is a surface of its own that ends where the next one begins. No single one of them divides the board; together they do it in one step.

- Shows: by several surfaces that divide it only together
- Settings: Pieces along the board 2 to 5; Pieces across the board 2 to 4; Height of the knobs 7 to 12 mm; Height of the lifted pieces 0 to 30 mm
- Calls: `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::extrude` `echoes_kernel::split::partition::split_solid`

**[Hot air balloon](src/booleans/split_body/balloon.rs)** (`split_body_balloon`). The envelope is a surface without thickness: a ball on top that runs smoothly into a cone. A level plane divides it into two bands, a round upright surface takes off the crown, and planes through the axis cut the bands into panels of two colours.

- Shows: a surface body by a plane or another surface; by a plane
- Settings: Pairs of panels 2 to 7; Radius of the crown 12 to 32 mm; Height of the level cut below the middle -15 to 20 mm; Room between the parts 0 to 8 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::extrude` `echoes_kernel::solid::revolve` `echoes_kernel::split::split` `echoes_kernel::surface::divided`

### Divide faces (`split_face`)

Divides faces of a body along a curve, a knife or its outline, without changing its shape. Each part is a face of its own, to colour it or to treat it on its own.

- Built: along a curve on the face; by a plane, a surface or a sketch thrown onto it; along the silhouette seen from a direction

**[Beach ball](src/booleans/split_face/beach_ball.rs)** (`split_face_beach_ball`). A ball is one single face. To paint it in stripes, lines of a sketch thrown onto it divide that face: two level ones cut off a cap at each pole, and others through the axis share the belt between them into equal gores. The shape of the ball does not change at all.

- Shows: by a plane, a surface or a sketch thrown onto it
- Settings: Lines through the axis 2 to 4; Size of the caps 12 to 40 deg; How far one gore is peeled off 6 to 22 mm
- Calls: `echoes_kernel::face::split_face` `echoes_kernel::moved` `echoes_kernel::solid::sphere` `echoes_kernel::split::partition::faces_alone` `echoes_kernel::topology` `echoes_kernel::turn`

**[Tennis ball seam](src/booleans/split_face/tennis_ball.rs)** (`split_face_tennis_ball`). A tennis ball is covered by two pieces of felt of the same shape, joined along one wavy seam. A closed curve that lies on the sphere divides its single face into exactly these two pieces.

- Shows: along a curve on the face
- Settings: Swing of the seam 0.15 to 0.4; Radius of the ball 16 to 26 mm; Gap between the pieces 3 to 16 mm
- Calls: `echoes_kernel::face::split_face` `echoes_kernel::moved` `echoes_kernel::solid::sphere` `echoes_kernel::split::partition::faces_alone` `echoes_kernel::topology` `echoes_kernel::turn`

**[Bottle with a label field](src/booleans/split_face/label.rs)** (`split_face_label`). Where a bottle gets its label and its ring of paint, the face is divided, so that each field can be coloured on its own. A drawing of the field is thrown straight onto the round wall; two level planes mark the ring on the neck.

- Shows: by a plane, a surface or a sketch thrown onto it
- Settings: Width of the label 24 to 42 mm; Height of the label 24 to 40 mm; Half the width of the diamond 5 to 10 mm; Width of the ring on the neck 3 to 9 mm
- Calls: `echoes_kernel::face::split_face` `echoes_kernel::join` `echoes_kernel::moved` `echoes_kernel::solid::cone` `echoes_kernel::split::partition::faces_alone` `echoes_kernel::surface::thicken` `echoes_kernel::topology`

**[Dumbbell and its parting line](src/booleans/split_face/dumbbell.rs)** (`split_face_dumbbell`). A dumbbell of two balls and a bar is moulded in two halves. Seen along the way the mould opens, every face has an outline: there it stops looking towards one half and starts looking towards the other. The faces are divided along that line, and the line is where the halves of the mould must meet.

- Shows: along the silhouette seen from a direction
- Settings: Direction of the mould, away from upright 0 to 50 deg; Radius of the balls 11 to 15 mm; How far the halves are apart 20 to 44 mm
- Calls: `echoes_kernel::join` `echoes_kernel::mould::split_silhouette` `echoes_kernel::moved` `echoes_kernel::solid::sphere` `echoes_kernel::split::partition::faces_alone` `echoes_kernel::topology`

### Curve in which two bodies cross (`section_curve`)

Finds the lines in which two bodies, surfaces or curves cross, as exact curves, and what a plane cuts out of a body, as flat areas with their holes.

- Built: of two surfaces, a curve and a surface, two curves; of two whole bodies, as chains of exact curves; plane through a body, as flat areas with holes

**[Branch pipe with its cutting template](src/booleans/section_curve/pipe_saddle.rs)** (`section_curve_pipe_saddle`). Before a branch is welded to a pipe, its end is cut to fit. The operation finds the curve in which the two walls cross, as an exact curve. Unrolled, it becomes the paper template that a pipe fitter wraps around the branch to mark the cut.

- Shows: of two whole bodies, as chains of exact curves
- Settings: Diameter of the branch 22 to 36 mm; Angle between the pipes 45 to 90 deg; Branch moved off the middle 0 to 6 mm; Distance that the branch is lifted off 10 to 40 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::face::split_face` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::topology` `echoes_kernel::view::crossings`

**[Why a slanted cut of a cone is an ellipse](src/booleans/section_curve/conic.rs)** (`section_curve_conic`). A clear cone, a cutting plane and two balls that touch both. The plane touches the balls in the two foci of the ellipse. The operation crosses the cone with the plane, a line on the cone with the plane and with the ellipse, and cuts the cone solid for the flat face beside it.

- Shows: of two surfaces, a curve and a surface, two curves; plane through a body, as flat areas with holes
- Settings: Tilt of the plane 10 to 34 deg; Half angle of the cone 16 to 24 deg; Where the line runs down the cone -140 to -20 deg
- Calls: `echoes_kernel::curve::crossing::curve_and_curve` `echoes_kernel::curve::crossing::curve_and_surface` `echoes_kernel::curve::crossing::surfaces` `echoes_kernel::cut` `echoes_kernel::moved` `echoes_kernel::solid::cone` `echoes_kernel::solid::cuboid` `echoes_kernel::solid::sphere` `echoes_kernel::view::section`

**[Volcano with contour lines](src/booleans/section_curve/volcano.rs)** (`section_curve_volcano`). A small landscape model. The operation cuts the mountain with level planes, one above the other, and gets flat areas with exact borders, with the crater as a hole. Their borders are the contour lines of a map, and the areas, pushed up to thin sheets, build the mountain again as a layer model.

- Shows: plane through a body, as flat areas with holes
- Settings: Height between two contour lines 3 to 6 mm; Diameter of the crater 12 to 20 mm; Which sheet is lifted out, counted from the top 1 to 5
- Calls: `echoes_kernel::area` `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::moved` `echoes_kernel::solid::cone`

### Where two bodies touch (`contact`)

Finds the part of their faces that two bodies share where they touch without overlapping, and hands it back as a surface. Its area is what carries the load, seals the oil or lets heat through.

- Built: common part of their faces, as a surface

**[Gearbox foot on its base](src/booleans/contact/gear_foot.rs)** (`contact_gear_foot`). The flange of a small gearbox stands on a thick base plate. The plate has an oil groove and threaded holes, the flange has wider holes for the screws. The operation finds the part of the two faces that really touch: that is the area that carries the box and keeps the oil in.

- Shows: common part of their faces, as a surface
- Settings: Width of the flange 80 to 104 mm; Width of the oil groove 2 to 8 mm; Diameter of the screw holes in the flange 7 to 11 mm; Distance that the parts are pulled apart 30 to 60 mm
- Calls: `echoes_kernel::contact` `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved`

**[Shaft in a split bearing](src/booleans/contact/bearing.rs)** (`contact_bearing`). The lower half of a plain bearing: a housing, a half shell of bronze with an oil groove, and the shaft that rests in it. The operation finds where round faces lie on each other, once between shaft and shell and once between shell and housing.

- Shows: common part of their faces, as a surface
- Settings: Diameter of the shaft 30 to 50 mm; Length of the bearing 40 to 70 mm; Width of the oil groove 3 to 14 mm; Distance that the parts are pulled apart 26 to 48 mm
- Calls: `echoes_kernel::contact` `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved`

**[Dovetail slide](src/booleans/contact/dovetail.rs)** (`contact_dovetail`). The carriage of a machine slide on its rail. The rail has the slanted shape of a dovetail, so the carriage can only move along it. The operation finds the faces on which the two glide, and with them how much of the slide still carries when the carriage hangs over the end.

- Shows: common part of their faces, as a surface
- Settings: Carriage moved toward the front 0 to 70 mm; Slope of the flanks 50 to 70 deg; Width of the oil groove 3 to 12 mm; Distance that the parts are pulled apart 24 to 44 mm
- Calls: `echoes_kernel::contact` `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::moved`

### All pieces that several bodies divide each other into (`general_fuse`)

Divides bodies, surfaces and curves by each other into all their pieces at once. One can then pick the pieces one wants, fill the closed rooms, or keep two materials with their common wall.

- Built: every cell between bodies, to pick some of them; closed rooms between surfaces and planes become solids (boundary fill); two materials with a wall between them; curves divided by solids, surface bodies and each other

**[Venn puzzle of three balls](src/booleans/general_fuse/venn.rs)** (`general_fuse_venn`). The diagram of three sets, built as a puzzle in space. The operation divides three balls that lie in each other into all pieces at once: three that belong to one ball, three that belong to two, and one in the middle that belongs to all.

- Shows: every cell between bodies, to pick some of them
- Settings: Radius of the balls 16 to 21 mm; Distance between the middles 17 to 23 mm; How far the pieces are pulled apart 6 to 16 mm
- Calls: `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::sphere` `echoes_kernel::split::partition::divide`

**[Tank trailer with its compartments](src/booleans/general_fuse/tanker.rs)** (`general_fuse_tanker`). A road tank that carries liquid in compartments, so that it does not slosh. The tank wall is only a surface, the baffles and the level of the liquid are endless planes. Boundary fill finds every closed room between them and makes each a solid: the liquid in one compartment.

- Shows: closed rooms between surfaces and planes become solids (boundary fill)
- Settings: Compartments 3 to 5; Level of the liquid above the middle -18 to 20 mm; Height of the liquid lifted out 62 to 92 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::revolve` `echoes_kernel::solid::spaces`

**[Stripped three-wire lead](src/booleans/general_fuse/cable.rs)** (`general_fuse_cable`). A short power lead with both ends stripped for connecting. It starts as seven round bars that lie in each other: the jacket, three insulations and three copper wires. The operation divides them all and builds one solid for each material, with one common wall between neighbours and no material twice.

- Shows: two materials with a wall between them
- Settings: Diameter of the insulation 9 to 11 mm; Diameter of the copper wire 4 to 7 mm; Length of insulation that shows at each end 10 to 22 mm
- Calls: `echoes_kernel::contact` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::split::partition::select`

**[Cable runs through walls and floor](src/booleans/general_fuse/conduit.rs)** (`general_fuse_conduit`). Two cable runs through a small piece of a house: they cross walls, a floor, a membrane against damp and each other. The operation divides the lines at every such place and says for each piece in which wall it lies. Those pieces need a protective sleeve.

- Shows: curves divided by solids, surface bodies and each other
- Settings: Thickness of the outer wall 10 to 22 mm; Thickness of the inner wall 6 to 12 mm; Slant of the main run -14 to 14 deg
- Calls: `echoes_kernel::split::partition::divide_curves`

### Bodies that repeat or share their faces (`periodic`)

Takes solids that touch and gives every pair of neighbours one common face with the same edges and the same net of triangles, as a simulation needs it. Or cuts one solid so that copies of it fit to each other without a gap: what sticks out on one side comes in on the other.

- Built: cut so that copies fit without a gap; neighbours that share one common face, for simulation

**[Brick wall in running bond](src/booleans/periodic/brick_wall.rs)** (`periodic_brick_wall`). The bricks of a wall are separate solids that only touch. For a simulation of the wall, each pair of neighbours needs one face in common: where a brick lies on two others, its underside is divided between them.

- Shows: neighbours that share one common face, for simulation
- Settings: Shift of every other course 8 to 32 mm; Courses 3 to 6; Bricks in a course 3 to 5; How far the brick is pulled out 25 to 60 mm
- Calls: `echoes_kernel::topology`

**[Honeycomb sandwich panel](src/booleans/periodic/honeycomb.rs)** (`periodic_honeycomb`). A light panel: a core of six-sided tubes between two thin skins, glued together. Each tube is its own solid. Common faces tie them into one net: every wall between two tubes once, and the ring of each tube on both skins.

- Shows: neighbours that share one common face, for simulation
- Settings: Side of a cell 7 to 13 mm; Thickness of a cell wall 0.8 to 2.5 mm; Height of the core 8 to 24 mm; Cells in a row 3 to 5; Rows 2 to 4
- Calls: `echoes_kernel::moved` `echoes_kernel::topology` `echoes_kernel::turn`

**[Foam of equal cells](src/booleans/periodic/foam.rs)** (`periodic_foam`). A model of a foam for simulation. Every bubble is a cube with its eight corners cut off, so that it has six squares and eight hexagons. Such cells fill space: a second layer settles into the dents of the first, and each touching pair gets one face in common.

- Shows: neighbours that share one common face, for simulation
- Settings: Width of a cell 12 to 28 mm; Cells along a side of the lower layer 2 to 4; How far a cell is lifted out 10 to 30 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::solid::cuboid`

**[Fibre composite cells](src/booleans/periodic/composite.rs)** (`periodic_composite`). A plate of clear resin with round fibres in rows, built from one cell that repeats. Each fibre sticks out a little. Common faces join fibre to resin along the round wall, only as far as they touch, and cell to cell across the flat sides.

- Shows: neighbours that share one common face, for simulation
- Settings: Side of a cell 16 to 28 mm; Diameter of a fibre 7 to 14 mm; How far the fibres stick out 0 to 10 mm; Cells in a row 3 to 5; Rows 2 to 4
- Calls: `echoes_kernel::cut` `echoes_kernel::split::partition::common_face`

**[Concrete that goes on for ever](src/booleans/periodic/concrete.rs)** (`periodic_concrete`). To find out how strong concrete is, a simulation takes one small cube of cement with stones in it and lets it repeat in all directions. A stone in the side of the cube is cut there, and the rest of it comes in from the opposite side. So cubes beside each other fit without a gap, and every stone is whole again.

- Shows: cut so that copies fit without a gap
- Settings: Stones in a cell 3 to 9; Size of the stones 0.7 to 1.1; What sticks out (comes back, is cut off); Cells along each side 1 to 3
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::meshes::groups` `echoes_kernel::pattern::periodic_together` `echoes_kernel::pattern::repeated_cell` `echoes_kernel::solid::sphere` `echoes_kernel::topology`

**[Trivet with a pattern of rings](src/booleans/periodic/trivet.rs)** (`periodic_trivet`). Rings that reach to the middle of their neighbours make a pattern of petals. One ring is six times as large as the cell in which it stands. Cut so that everything outside comes back in, that small cell holds the whole pattern, and its copies stand beside each other without a seam. The two steps have 60 degrees between them.

- Shows: cut so that copies fit without a gap
- Settings: From ring to ring 24 to 36 mm; Width of a ring 2 to 4 mm; Height 4 to 12 mm; Gap between the four copies 1 to 10 mm
- Calls: `echoes_kernel::intersect` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::pattern::periodic` `echoes_kernel::pattern::repeated_cell`

## Pulling and repairing faces

### Which face became which (`history`)

Tells for every face of a finished part from which face of the parts before it comes. So paint, names and sizes stay with their faces when the part is worked on.

- Built: faces known again by their surface; for every step a list: new, changed and lost faces and edges, by number

**[Bearing bracket, cast and machined](src/faces/history/bracket.rs)** (`history_bracket`). A cast bracket for a shaft goes to the machine shop: its foot, its two ends and the oil nipple are milled flat, the cored hole is bored to size, and the bolts get their holes. The faces of the finished part are compared with those of the casting, and every face is painted by what became of it.

- Shows: faces known again by their surface
- Settings: Diameter of the bore 30 to 44 mm; Milled off at both ends 0.5 to 5 mm; Diameter of the bolt holes 7 to 14 mm; Flat seats for the bolt heads on or off
- Calls: `echoes_kernel::common` `echoes_kernel::cut` `echoes_kernel::edge::fillet` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::origin::origins` `echoes_kernel::topology`

**[Welded bearing stand](src/faces/history/stand.rs)** (`history_stand`). Five pieces of steel become one stand: a base, an upright plate, two ribs and a tube. Each face of the joined stand still knows its piece, so it keeps the colour of that piece. Where faces of two pieces meet, somebody has to weld: these edges are the seams.

- Shows: faces known again by their surface
- Settings: Length of the ribs 20 to 60 mm; Outer diameter of the tube 30 to 60 mm; Thickness of the upright plate 6 to 16 mm; Gap between the loose pieces 5 to 40 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::origin::origins` `echoes_kernel::topology`

**[Camera, painted before it was finished](src/faces/history/camera.rs)** (`history_camera`). The rough body of a camera gets its colours first: leather around the middle, bright metal above and below. Only then come the lens mount, the grooves of the grip, the button, the dial and the rounded rim. Every face of the finished body is known again by the surface on which it lies, and so it keeps its colour.

- Shows: faces known again by their surface
- Settings: Leather (Black, Red, Green, Wood); Grooves in the grip 0 to 6; Diameter of the lens mount 34 to 45 mm; Distance of lens, dial and button 8 to 50 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::edge::fillet` `echoes_kernel::join` `echoes_kernel::moved` `echoes_kernel::solid::cone` `echoes_kernel::topology`

**[Bearing cover, step by step](src/faces/history/cover_steps.rs)** (`history_cover_steps`). The cover of a bearing is a list of six steps: a disc, a hub on it, a bore, a circle of bolt holes, a rounding at the foot of the hub, and at last its top is milled off. After every step the list says by number which faces and edges came through whole, which changed, which are new and which are lost.

- Shows: for every step a list: new, changed and lost faces and edges, by number
- Settings: Bolt holes 3 to 8; Diameter of the bore 16 to 34 mm; Rounding at the foot of the hub 1.5 to 6 mm; Milled off the hub 1 to 8 mm
- Calls: `echoes_kernel::measure` `echoes_kernel::moved`

### Push and pull faces (`offset_face`)

Pushes or pulls faces of a finished body: a flat face moves, a hole or a rounding gets another size, a curved face becomes thicker or thinner. The neighbours follow by themselves.

- Built: flat faces, neighbours follow; round faces: a hole becomes wider, a rounding gets another radius; free faces

**[Hand lever with a changed bore and boss](src/faces/offset_face/lever.rs)** (`offset_face_lever`). A forged brake lever gets a thicker pivot, a longer cable seat and a lighter blade. Nothing is drawn again: the wall of the pivot bore, the top of the cable boss and the floor of the web pocket are pushed, and everything beside them follows.

- Shows: flat faces, neighbours follow; round faces: a hole becomes wider, a rounding gets another radius
- Settings: New diameter of the pivot bore 15 to 22 mm; Cable boss raised by 1 to 12 mm; Web pocket deepened by 1 to 5.5 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::edge::fillet` `echoes_kernel::face::offset_face` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::topology`

**[Plug housing in three roundnesses](src/faces/offset_face/plug.rs)** (`offset_face_plug`). The housing of a power plug was drawn with roundings of 4 mm on every edge. The same finished body is made sharp, gently rounded and very round, only by giving its round faces another radius.

- Shows: round faces: a hole becomes wider, a rounding gets another radius
- Settings: Radius of the middle plug 1 to 5 mm; Radius of the right plug 6 to 9 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::edge::fillet` `echoes_kernel::face::round_face` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::cone` `echoes_kernel::solid::pipe` `echoes_kernel::solid::sphere` `echoes_kernel::topology`

**[Bicycle saddle with more or less padding](src/faces/offset_face/saddle.rs)** (`offset_face_saddle`). The top of a saddle is one free curved face. Pushing it out gives a thicker, softer saddle of the same shape; pushing it in gives a thin racing saddle. The side walls grow or shrink to meet it.

- Shows: free faces
- Settings: Top pushed out by -3 to 16 mm; Height of the dip in the middle 36 to 44 mm
- Calls: `echoes_kernel::common` `echoes_kernel::face::offset_face` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::extrude` `echoes_kernel::solid::pipe` `echoes_kernel::topology`

### Move and turn faces (`move_face`)

Shifts and turns faces of a finished body. One face alone tilts a wall; all faces of a hole, a slot or a boss move it as a whole. The neighbours stretch or shorten to stay closed.

- Built: faces shifted or turned, neighbours follow

**[Levelling foot with two wedges](src/faces/move_face/wedge.rs)** (`move_face_wedge`). A heavy machine is set level with wedges under its feet. Both wedges start as plain blocks: the top face of one and the bottom face of the other are turned by the same angle. A screw then pushes the upper wedge up the slope.

- Shows: faces shifted or turned, neighbours follow
- Settings: Angle of the two sliding faces 4 to 12 deg; Upper wedge pushed up the slope by 0 to 22 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::face::move_face` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::topology` `echoes_kernel::turn`

**[Bell crank with a moved slot and eye](src/faces/move_face/crank.rs)** (`move_face_crank`). A bell crank carries a push from one rod to another. To change how far it moves, the slot in one arm is shifted and turned, and the eye with its boss on the other arm is shifted, without drawing the crank again.

- Shows: faces shifted or turned, neighbours follow
- Settings: Slot shifted along its arm by -8 to 12 mm; Slot turned by -20 to 20 deg; Eye shifted along its arm by -16 to 5 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::edge::fillet` `echoes_kernel::face::move_face` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::topology` `echoes_kernel::turn`

**[Desk instrument with a leaning front](src/faces/move_face/console.rs)** (`move_face_console`). An instrument on a desk is easier to read when its front leans back. The front face is turned about its lower edge together with the faces of the screen recess and of all holes, and the back wall is shifted to make the case deeper.

- Shows: faces shifted or turned, neighbours follow
- Settings: Lean of the front 5 to 32 deg; Back wall shifted by -15 to 40 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::face::move_face` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid` `echoes_kernel::topology` `echoes_kernel::turn`

### Replace a face (`replace_face`)

Puts another surface in the place of a face: a plane, the surface of a face of another part, or a whole surface body. The walls around the face grow or shrink to meet it.

- Built: by a plane, a face or a surface body, neighbours follow

**[Instrument foot fitted onto a pipe](src/faces/replace_face/saddle.rs)** (`replace_face_saddle`). A cast foot carries an instrument on a pipe. It is drawn with a flat underside first. Then the underside is replaced by the outer face of the pipe itself, and the walls of the pad and of its holes follow down to it, so that the foot sits on the pipe without any gap.

- Shows: by a plane, a face or a surface body, neighbours follow
- Settings: Diameter of the pipe 84 to 160 mm; Width of the pad across the pipe 50 to 72 mm; Height of the flat underside above the pipe 0 to 6 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::face::replace_face` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::topology` `echoes_kernel::turn`

**[Soap dish with a wavy rim](src/faces/replace_face/dish.rs)** (`replace_face_dish`). A soap dish is drawn with a flat rim. Then the flat rim is replaced by a wavy surface body. All walls, inside and outside, grow up or shrink down to the wave, while floor, ribs and drain slots stay as they are.

- Shows: by a plane, a face or a surface body, neighbours follow
- Settings: Waves along the dish 1 to 4; Height of the waves up and down 2 to 9 mm; Middle height of the rim 26 to 36 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::face::replace_face` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::extrude` `echoes_kernel::topology`

**[Nest box with a slanted roof](src/faces/replace_face/birdhouse.rs)** (`replace_face_birdhouse`). A nest box is drawn with a flat top. Rain would stand on a flat roof, so the top rim of the four walls is replaced by a slanted plane. The walls grow on the high side and shrink on the low side, and the roof board lies flat on them.

- Shows: by a plane, a face or a surface body, neighbours follow
- Settings: Slope of the roof 6 to 30 deg; The roof falls to the (front, back, side); Diameter of the entrance hole 26 to 40 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::face::replace_face` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::topology` `echoes_kernel::turn`

### Take faces away and close the gap (`delete_face`)

Takes chosen faces away from a body. The neighbours grow until the gap is closed, so that holes, pockets, bosses, roundings and bevels vanish. Without closing, a surface body stays.

- Built: holes, pockets, bosses; roundings and bevels; without closing: gives a surface body

**[Electronics housing, cleared for simulation](src/faces/delete_face/enclosure.rs)** (`delete_face_enclosure`). A housing has screw bosses, vent slots, a cable hole, mounting holes and two shallow pockets. A simulation needs none of these small shapes, and each would cost many elements. Their faces are named and deleted, and the floor and walls close again.

- Shows: holes, pockets, bosses
- Settings: Take away the holes and slots on or off; Take away the pockets on or off; Take away the screw bosses on or off; Vent slots in the front 3 to 8
- Calls: `echoes_kernel::cut` `echoes_kernel::face::delete_face` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::origin::origins` `echoes_kernel::topology`

**[Die-cast clamping knob, simplified](src/faces/delete_face/knob.rs)** (`delete_face_knob`). A star-shaped knob that a hand turns to clamp something. As a casting it has bevels on its upright edges and on its hub, and roundings above and below. For a drawing or a simulation these are deleted in two goes: first the roundings, then the bevels.

- Shows: roundings and bevels
- Settings: Number of lobes 4 to 6; Width of the bevels 3 to 5 mm; Radius of the roundings 2 to 3 mm; Thickness of the star 16 to 26 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::edge::chamfer` `echoes_kernel::edge::fillet` `echoes_kernel::face::delete_face` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::topology`

**[Lamp shade from a turned blank](src/faces/delete_face/shade.rs)** (`delete_face_shade`). A lamp shade is a thin skin of one curved shape. It is turned first as a solid blank. Then the flat end faces are taken away without closing the gap, so that only the skin remains, as a surface body, open for the light and the bulb.

- Shows: without closing: gives a surface body
- Settings: Open ends (both, top, bottom); Radius at the lower rim 55 to 85 mm; Radius at the upper rim 22 to 40 mm; Height of the shade 70 to 115 mm
- Calls: `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::cone` `echoes_kernel::solid::revolve` `echoes_kernel::solid::sphere` `echoes_kernel::surface::delete_faces` `echoes_kernel::topology`

### One face out of several on the same surface (`merge_faces`)

Joining and cutting leave one face where several lay on the same plane or cylinder and touched, so no lines are left where the pieces met; nobody has to ask for it. Faces on different surfaces become one free surface on request, within a tolerance.

- Built: after joining and cutting, by itself; neighbours on different surfaces become one free surface within a tolerance

**[Stepped gable of bricks](src/faces/merge_faces/gable.rs)** (`merge_faces_gable`). The end wall of a model house is built brick by brick and then joined. All the small fronts lie in one plane and touch, so they become one face, even after a door and a round window are cut through the wall.

- Shows: after joining and cutting, by itself
- Settings: Bricks in the bottom row 9 to 11; Rows of bricks 6 to 8; Diameter of the round window 10 to 18 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::moved` `echoes_kernel::solid::extrude` `echoes_kernel::topology`

**[Pipe spool welded from short pieces](src/faces/merge_faces/pipe_spool.rs)** (`merge_faces_pipe_spool`). A length of pipe with two flanges is put together from short pieces of the same diameter. Their walls lie on one cylinder, so after joining the whole run has one outer wall and one bore, with no ring where they met.

- Shows: after joining and cutting, by itself
- Settings: Pieces of pipe 2 to 6; Length of one piece 26 to 45 mm; Outer diameter 26 to 44 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::moved` `echoes_kernel::topology`

**[Tray milled in overlapping passes](src/faces/merge_faces/tray.rs)** (`merge_faces_tray`). A parts tray is milled out of a block: the cutter goes along it several times, each pass overlapping the one before. Every pass has a floor of its own on the same plane, and the milled tray has exactly one.

- Shows: after joining and cutting, by itself
- Settings: Passes of the cutter 2 to 7; Diameter of the cutter 12 to 22 mm; Depth of the tray 5 to 14 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::topology`

**[Chisel with a handle of one free surface](src/faces/merge_faces/chisel.rs)** (`merge_faces_chisel`). The handle of a chisel was turned in straight pieces, so six cones lie one behind the other and the hand feels every edge. One free surface takes their place. It stays within a tolerance of the cones, and its two ends stay the same circles.

- Shows: neighbours on different surfaces become one free surface within a tolerance
- Settings: Largest distance from the cones 0.15 to 0.8 mm; Radius of the belly 9 to 11.5 mm; Radius of the waist 7 to 8.5 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::face::merge_faces` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::solid::revolve` `echoes_kernel::topology`

### Recognise holes, roundings and pockets of a foreign body (`feature_find`)

Looks at a body from a file, which has no history, only faces and edges, and names what a person would see in it: holes with their steps, pins that stand on it, roundings, bevels, pockets and ribs, each with its sizes.

- Built: lists of holes, roundings, bevels, pockets with their sizes

**[Pump foot from a file](src/faces/feature_find/pump_housing.rs)** (`feature_find_pump_housing`). A supplier sends the foot of a small pump as a STEP file, so nothing is known about how it was drawn. From its faces alone come the screw holes with their counterbores, the spigot with its bore, the ribs, the seal pocket and the rounded and bevelled edges, each with its sizes.

- Shows: lists of holes, roundings, bevels, pockets with their sizes
- Settings: Diameter of the screw holes 5.5 to 9 mm; Depth of the seal pocket 3 to 7 mm; Height of the spigot 18 to 28 mm; Thickness of the ribs 3 to 5 mm; Width of the bevels 1 to 2 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::edge::chamfer` `echoes_kernel::hole::hole` `echoes_kernel::join` `echoes_kernel::topology`

**[Milled camera plate from a file](src/faces/feature_find/camera_plate.rs)** (`feature_find_camera_plate`). A milled aluminium plate for a camera arrives as a STEP file. The lists tell a shop what to do: which pockets to mill and how deep, which cutter fits their corners, which screw holes to countersink, and that the walls left between the pockets are thin ribs.

- Shows: lists of holes, roundings, bevels, pockets with their sizes
- Settings: Depth of the pockets 4 to 6 mm; Radius of the cutter 3 to 6 mm; Thickness of the walls between pockets 2 to 3.5 mm; Diameter of the screw holes 3 to 5.5 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::edge::chamfer` `echoes_kernel::hole::hole` `echoes_kernel::topology`

**[Wheel hub from a file](src/faces/feature_find/wheel_hub.rs)** (`feature_find_wheel_hub`). A turned wheel hub comes as a STEP file. Its bolt holes are found as equal holes on a circle, its bore with the recess for the bearing as a counterbore, the grease hole as a hole that opens into the bore, and the rounded foot and bevelled rims with their sizes.

- Shows: lists of holes, roundings, bevels, pockets with their sizes
- Settings: Bolts on the circle 4 to 8; Diameter of the bolt holes 9 to 13 mm; Radius at the foot of the hub 3 to 7 mm; Height of the hub 24 to 36 mm; Bevel of the rims 0.8 to 2 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::hole::hole` `echoes_kernel::inspect::hole_groups` `echoes_kernel::solid::revolve` `echoes_kernel::topology`

### Repair a damaged body from a file (`heal`)

Repairs a body that came from a file in pieces that do not fit together. It puts the sides of outlines in order, closes gaps and lost seams, turns faces that look the wrong way, takes out faces and edges that are too small and takes apart outlines that cross. Nothing moves farther than the reach that is allowed, and the answer names each fault with its place and size.

- Built: order and direction of edges, missing seams, gaps in outlines; faces that look the wrong way; edges and faces that are too small; outlines that cross themselves

**[Bearing block with open outlines](src/faces/heal/bearing.rs)** (`heal_bearing`). A bearing block comes from a file in which every face has edges of its own that stop short of each other, some stand in the wrong order or run backwards, and the bore has lost its seam. The repair closes all of it into one solid again.

- Shows: order and direction of edges, missing seams, gaps in outlines
- Settings: Each edge stops short by 0.015 to 0.03 mm; Sides out of order and backwards on or off; Bore and screw holes lost their seam on or off; How far the faces float apart 0.3 to 0.6
- Calls: `echoes_kernel::cut` `echoes_kernel::file::exact` `echoes_kernel::repair::heal` `echoes_kernel::repair::look`

**[Gear pump housing with turned faces](src/faces/heal/pump.rs)** (`heal_pump`). A gear pump housing with its two gear pockets, ports, screw holes and a closed cast-in hollow comes from a file in which some faces look into the material instead of out of it. The repair turns them back.

- Shows: faces that look the wrong way
- Settings: What is turned (Some faces, The whole body inside out); How many faces are turned 1 to 9; The faces of the hollow are turned too on or off; How far the faces float apart 0.6 to 0.9
- Calls: `echoes_kernel::cut` `echoes_kernel::examine` `echoes_kernel::file::exact` `echoes_kernel::file::faces` `echoes_kernel::repair::heal`

**[Camera plate with slivers at its corners](src/faces/heal/plate.rs)** (`heal_plate`). A quick release plate for a camera comes from a file in which its corners are cut off by a few thousandths of a millimetre: faces and edges far too small to mill or to mesh. The repair takes them out and lets the walls beside them meet again.

- Shows: edges and faces that are too small
- Settings: How much is cut off each corner 0.002 to 0.006 mm; How many corners are cut 1 to 8; Thickness of the plate 5 to 12 mm
- Calls: `echoes_kernel::file::exact` `echoes_kernel::file::faces` `echoes_kernel::repair::heal`

**[Gasket whose outlines cross themselves](src/faces/heal/gasket.rs)** (`heal_gasket`). The outline of a pump cover gasket was drawn carelessly: its sides shoot past the corners, two screw holes lie over each other and one reaches over the edge. No part can be cut from that. The repair takes the outlines apart where they cross and makes a sound face of them.

- Shows: outlines that cross themselves
- Settings: How far the sides shoot past the corners 2 to 6 mm; Distance of the two holes over each other 4 to 8 mm; A hole reaches over the upper edge on or off; The sides of the window shoot past, too on or off
- Calls: `echoes_kernel::file::exact` `echoes_kernel::repair::heal` `echoes_kernel::repair::look`

### Is a body valid (`check`)

Looks whether a body is sound: whether it is closed, with two faces at every edge, whether its edges lie where its faces and triangles are, whether it goes through itself somewhere, and which faces, edges and borders break the limits of a design office.

- Built: closed, every edge with two faces; edges that lie beside their faces; a body that crosses itself; small faces, short edges, open borders as a list

**[Toolbox with a missing wall](src/faces/check/toolbox.rs)** (`check_toolbox`). Before a part is printed or milled, it has to be closed. The check walks every edge: a sound toolbox has two faces at each, and a toolbox that lost a face in a file has edges with one face only, which are drawn in red.

- Shows: closed, every edge with two faces
- Settings: Face that is missing (front wall, end wall, top of the lid); Length of the box 70 to 120 mm; Height of the lower part 26 to 48 mm
- Calls: `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::topology`

**[Inspection tray for five parts](src/faces/check/inspection.rs)** (`check_inspection`). Five small parts come from files and are checked before they go on: a flange, a nut, a bracket, a knob and a spacer. A turned triangle, a lost triangle or a lost face leaves edges that do not have two good faces.

- Shows: closed, every edge with two faces
- Settings: Nut: one triangle turned over on or off; Bracket: one triangle lost on or off; Knob: a face lost on or off; Flange: one triangle lost on or off
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::moved` `echoes_kernel::topology`

**[Heat sink with edges gone astray](src/faces/check/heat_sink.rs)** (`check_heat_sink`). A file can hold an edge that does not lie where its two faces meet, although the triangles of the body are right. The check measures every edge against the triangles and names those that take another way.

- Shows: edges that lie beside their faces
- Settings: Edges stored wrong 1 to 7; How far a wrong edge swings 3 to 10 mm; Fins 7 to 9; Length of the fins 40 to 70 mm
- Calls: `echoes_kernel::astray` `echoes_kernel::join` `echoes_kernel::moved` `echoes_kernel::topology`

**[Imported gearbox cover with planted faults](src/faces/check/gearbox_cover.rs)** (`check_gearbox_cover`). A cover comes from a file before it goes to the machine. The check lists every place that a mill would trip over: open borders, faces narrower than 0.01 mm and edges shorter than 0.01 mm, each with its size.

- Shows: small faces, short edges, open borders as a list
- Settings: Face that is lost (top of the large boss, bore of the large boss); Width of the step along the side 0.004 to 0.016 mm; Size of the notch at the corner 0.006 to 0.024 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::inspect::weak_spots` `echoes_kernel::join` `echoes_kernel::moved` `echoes_kernel::topology`

**[Perfume bottle skin with an open seam](src/faces/check/bottle.rs)** (`check_bottle`). A designer hands over the skin of a bottle. Before it can get a wall, it has to be closed: the check finds where it is not, chains the open sides into whole borders and gives the length of each.

- Shows: small faces, short edges, open borders as a list
- Settings: Width of the open seam 1 to 30 deg; Width of the missing patch 8 to 24 mm; Height of the missing patch 10 to 30 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::inspect::weak_spots` `echoes_kernel::moved` `echoes_kernel::solid::revolve` `echoes_kernel::topology`

**[Bracket with slivers from a cut a hair beside a face](src/faces/check/bracket_slivers.rs)** (`check_bracket_slivers`). A pocket is meant to go through the whole side of a bracket, but the tool stops a hair before the outer face. What is left is thinner than any mill can make and breaks the next program that reads the part.

- Shows: small faces, short edges, open borders as a list
- Settings: How far beside the face the tool stops 0.002 to 0.02 mm; Height of the upright wall 36 to 60 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::inspect::weak_spots` `echoes_kernel::join` `echoes_kernel::moved` `echoes_kernel::topology`

**[Crossover over three hydraulic lines](src/faces/check/pipe_run.rs)** (`check_pipe_run`). A crossover jumps over three hydraulic lines. All four are one body, as a file brings them, and every face of it is sound by itself. The check finds where the body goes through itself, and where it only touches.

- Shows: a body that crosses itself
- Settings: Jump over the first line 5 to 18 mm; Jump over the second line 5 to 18 mm; Jump over the third line 5 to 18 mm; Diameter of all pipes 9 to 13 mm
- Calls: `echoes_kernel::crosses_itself` `echoes_kernel::cut` `echoes_kernel::moved` `echoes_kernel::solid::pipe` `echoes_kernel::topology` `echoes_kernel::view::crossings`

### Other form of the same body (`convert_shape`)

Gives a body other faces and other surfaces without moving its skin: faces divided by angle, by area, in rows, where they close or fold; all faces as splines or as Bezier patches; and planes, cylinders, cones, balls and rings found again in splines.

- Built: all faces as NURBS or Bezier patches; faces divided by angle, area, at a seam or at a kink; NURBS faces recognised as planes, cylinders, cones, balls, rings

**[Ball tank in plates](src/faces/convert_shape/ball_tank.rs)** (`convert_shape_ball_tank`). A tank for gas is a ball, welded from bent plates. A press takes plates up to a size, so the one face of the ball is divided: by the angle that a plate may bend, by its area, or in rows. The parts lie exactly on the ball.

- Shows: faces divided by angle, area, at a seam or at a kink
- Settings: Divided by (area, angle, rows); Largest plate by area, in 1000 mm² 0.3 to 1.2; Largest bend of a plate by angle 36 to 90 deg; Rows from pole to pole 2 to 6; Opened by 1 to 8 mm
- Calls: `echoes_kernel::convert::divided` `echoes_kernel::convert::exact` `echoes_kernel::cut` `echoes_kernel::solid::sphere`

**[Valve body from a spline file](src/faces/convert_shape/valve.rs)** (`convert_shape_valve`). Some programs write every face as a spline. Such a valve body looks right, but no face knows that it is a bore, so nothing can be measured or bored to size. Each face is compared with the simple shapes and gets the name and sizes it really has.

- Shows: NURBS faces recognised as planes, cylinders, cones, balls, rings; all faces as NURBS or Bezier patches
- Settings: Diameter of the bore 8 to 17 mm; Radius of the housing 16.5 to 21 mm; Rounding behind the flanges 1.5 to 2.5 mm; Bolt holes 4 to 8
- Calls: `echoes_kernel::convert::recognised` `echoes_kernel::convert::splines` `echoes_kernel::cut` `echoes_kernel::edge::fillet` `echoes_kernel::file::exact` `echoes_kernel::join` `echoes_kernel::solid::cone` `echoes_kernel::solid::sphere` `echoes_kernel::topology`

**[Pawn in Bezier patches](src/faces/convert_shape/pawn.rs)** (`convert_shape_pawn`). A turned pawn has planes, cylinders, cones, rings and a ball. Drawing programs and older machines often know one shape only: the Bezier patch, a small net of points that pulls a surface into form. Every face becomes such patches, without any error.

- Shows: all faces as NURBS or Bezier patches
- Settings: Radius of the head 7 to 10 mm; Radius of the foot 13 to 17 mm; Patches pulled apart by 1 to 6 mm
- Calls: `echoes_kernel::convert::beziers` `echoes_kernel::convert::body` `echoes_kernel::convert::exact` `echoes_kernel::convert::recognised` `echoes_kernel::measure` `echoes_kernel::solid::revolve`

**[Gaiter of a drive shaft](src/faces/convert_shape/gaiter.rs)** (`convert_shape_gaiter`). The rubber gaiter of a joint comes as one single spline face, although it folds a dozen times and goes all around. Many programs cannot work with such a face. It is divided at each fold into plain rings, and each ring into halves that have no seam.

- Shows: faces divided by angle, area, at a seam or at a kink; NURBS faces recognised as planes, cylinders, cones, balls, rings
- Settings: Folds 3 to 7; Depth of a fold 5 to 12 mm; Rings pulled apart by 3 to 12 mm; Parts around 2 to 4
- Calls: `echoes_kernel::convert::divided` `echoes_kernel::convert::exact` `echoes_kernel::convert::recognised` `echoes_kernel::measure` `echoes_kernel::solid::revolve` `echoes_kernel::surface::thicken`

### Take faces away and leave the gap (`open_face`)

Takes faces away from a solid and does not close the gap. What is left is a surface body: a skin without thickness, open where the faces were.

- Built: faces taken away without closing the gap, leaves a surface body

**[Measuring jug from a solid](src/faces/open_face/jug.rs)** (`open_face_jug`). A measuring jug starts as a full solid with a handle and a spout. Its top face is taken away, and the gap stays open: what is left is the thin skin of the jug. The rings on it mark every 100 ml.

- Shows: faces taken away without closing the gap, leaves a surface body
- Settings: Diameter of the jug 72 to 96 mm; Height of the jug 80 to 130 mm; Rounding at the bottom 3 to 16 mm; Take the bottom away too on or off
- Calls: `echoes_kernel::edge::fillet` `echoes_kernel::face::open_face` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::pipe` `echoes_kernel::topology`

**[Air duct, square to round](src/faces/open_face/duct.rs)** (`open_face_duct`). An extractor hood blows its air into a round pipe. A square-to-round piece with an elbow on top is first built as a full solid. Then its two end faces are taken away, so that air can go through, and flanges are put on.

- Shows: faces taken away without closing the gap, leaves a surface body
- Settings: Diameter of the round pipe 60 to 100 mm; Height of the square-to-round piece 60 to 130 mm; Angle of the elbow 30 to 90 deg
- Calls: `echoes_kernel::common` `echoes_kernel::face::open_face` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::cone` `echoes_kernel::solid::extrude` `echoes_kernel::solid::pipe` `echoes_kernel::topology`

**[Gearbox housing, opened up](src/faces/open_face/gearbox.rs)** (`open_face_gearbox`). A gearbox housing is a closed box with a hollow inside. To show what is in it, faces of the box are taken away: both skins of the front wall, and if wanted also of the top and the right side. The gears stay.

- Shows: faces taken away without closing the gap, leaves a surface body
- Settings: Walls that are taken away (front, front and top, front, top and right side); Teeth of the small gear 11 to 18; Teeth of the large gear 22 to 30
- Calls: `echoes_kernel::cut` `echoes_kernel::face::open_face` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::topology` `echoes_kernel::turn`

## Surfaces

### Close a border with a surface (`patch`)

Closes an open border with a surface: flat, bent, or going on smoothly from the faces around it, and also through points and curves that lie inside.

- Built: flat border, any outline; three or four bent sides; any number of sides, smooth, touching the neighbours (G0, G1, G2); also through given points and curves inside; three or four sides in no plane; a free border of a surface body, going on from it

**[Car door without its mirror](src/surfaces/patch/mirror_hole.rs)** (`patch_mirror_hole`). The door of a model car that gets cameras instead of mirrors. The hole of the mirror lies in a bent panel, so a flat plate would leave a dent. The patch takes the border of the hole and goes on from the door around it, with the same slope or even with the same bend.

- Shows: any number of sides, smooth, touching the neighbours (G0, G1, G2)
- Settings: The patch takes from the door (Slope and bend (G2), Slope (G1), Border only (G0)); Length of the hole 42 to 60 mm; Height of the hole 24 to 38 mm; Distance of the patch 0 to 60 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::intersect` `echoes_kernel::moved` `echoes_kernel::solid::extrude` `echoes_kernel::surface::patches::filled` `echoes_kernel::surface::stitch_pieces` `echoes_kernel::surface::trim` `echoes_kernel::topology`

**[Three clamping knobs](src/surfaces/patch/clamping_knobs.rs)** (`patch_clamping_knobs`). Knobs with lobes for the fingers, as on tripods and saddles. All three have the same wall, open at the top. Their tops are closed by patches with one side for each lobe: the first only touches the wall, the second leaves it with the same slope, the third also with the same bend. A flat patch closes each knob below.

- Shows: any number of sides, smooth, touching the neighbours (G0, G1, G2); flat border, any outline
- Settings: Lobes 3 to 5; Depth of the valleys 0.2 to 1; Lean of the wall at the top 10 to 40 deg; Distance of the patches 8 to 40 mm
- Calls: `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::surface::patch` `echoes_kernel::surface::patches::filled` `echoes_kernel::surface::stitch` `echoes_kernel::surface::stitch_pieces`

**[Festival tent](src/surfaces/patch/tent.rs)** (`patch_tent`). The model of a big tent, 1 to 50. Its cloth hangs between poles in a circle and is closed by one patch that has as many sides as there are poles. Two masts push it up from below: the patch goes through their tips. A rope between the masts lies in the cloth as well, so it makes a ridge.

- Shows: also through given points and curves inside; any number of sides, smooth, touching the neighbours (G0, G1, G2)
- Settings: Poles around it 5 to 12; Height of the masts 60 to 120 mm; Sag of the border between the poles 0 to 14 mm; Rope between the masts on or off
- Calls: `echoes_kernel::surface::patches::filled` `echoes_kernel::surface::patches::whole`

**[Garden roof like a flower](src/surfaces/patch/petal_roof.rs)** (`patch_petal_roof`). The model of a roof over a round bench, 1 to 40. Only four curves were drawn for a large leaf, and none of them lies in the plane of another. The patch between them is the leaf. The small leaves have three sides and end in a point. Both are made thicker and set around the column.

- Shows: three or four sides in no plane; three or four bent sides
- Settings: Leaves 5 to 9; Height of the outer ends 50 to 90 mm; Arch of the sides 5 to 35 mm; Bow of the outer end 2 to 24 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::surface::patch` `echoes_kernel::surface::patches::coons` `echoes_kernel::surface::patches::whole` `echoes_kernel::surface::stitch` `echoes_kernel::surface::stitch_pieces` `echoes_kernel::turn`

**[Gas bottle](src/surfaces/patch/gas_bottle.rs)** (`patch_gas_bottle`). A bottle for gas, as for a camping stove, in half its size. It begins as an open tube without a thickness. Two patches close its free borders: a flat one below, and one above that goes on from the wall without an edge, which gives half a ball. The foot is a flat patch too, with an outline like a clover leaf and holes in it.

- Shows: a free border of a surface body, going on from it; flat border, any outline
- Settings: Radius of the bottle 24 to 44 mm; Height of the tube 40 to 110 mm; Thickness of the wall 1 to 6 mm; Lobes of the foot 3 to 6
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::extrude` `echoes_kernel::surface::patch` `echoes_kernel::surface::patch_border` `echoes_kernel::surface::stitch` `echoes_kernel::surface::thicken` `echoes_kernel::topology`

### Ruled surface (`ruled`)

Makes surfaces out of straight lines: between two curves, or as strips that leave the edges of a face along it, square to it, in one direction or at an angle.

- Built: between two curves; from an edge: along its face, square to it, in a direction, at an angle

**[Cooling tower on straight legs](src/surfaces/ruled/cooling_tower.rs)** (`ruled_cooling_tower`). The model of a power station cooling tower, 1 to 800. Its wall is one ruled surface between a large circle at the bottom and a small one at the top. The top circle begins at another angle, so every straight line leans, and together the lines make a waist. Beside it stands the same surface as two rings and straight rods.

- Shows: between two curves
- Settings: Turn of the top circle 60 to 130 deg; Radius at the top 30 to 42 mm; Height of the wall 80 to 140 mm; Straight lines shown 12 to 36
- Calls: `echoes_kernel::measure` `echoes_kernel::solid::torus` `echoes_kernel::surface::ruled_between` `echoes_kernel::surface::stitch` `echoes_kernel::surface::stitch_pieces` `echoes_kernel::topology`

**[Bus stop with a saddle roof](src/surfaces/ruled/bus_stop.rs)** (`ruled_bus_stop`). A shelter for a bus stop, 1 to 25. Its roof is the ruled surface between two beams that are not in one plane: one rises to the right and the other one falls. The result is a saddle, called a hyperbolic paraboloid. It has straight lines in two directions, so it can be built from straight timber.

- Shows: between two curves
- Settings: Rise and fall of the corners 0 to 32 mm; Half length of the roof 55 to 90 mm; Half depth of the roof 32 to 52 mm; Timbers each way 3 to 11
- Calls: `echoes_kernel::measure` `echoes_kernel::surface::ruled_between` `echoes_kernel::topology`

**[Folded herb box](src/surfaces/ruled/herb_box.rs)** (`ruled_herb_box`). A box for herbs on a window sill, folded from sheet metal. Only the bottom is drawn. Each wall is a strip of straight lines that leaves one edge of the bottom. The choice says which way the lines go, and each strip has its own colour.

- Shows: from an edge: along its face, square to it, in a direction, at an angle
- Settings: Where the lines go (at an angle, along the face, square to it, in one direction); Fold angle (angle and direction) 30 to 75 deg; Width of the strips 20 to 42 mm; Round corners between the strips on or off
- Calls: `echoes_kernel::measure` `echoes_kernel::solid::cone` `echoes_kernel::solid::sphere` `echoes_kernel::surface::offset` `echoes_kernel::surface::ruled` `echoes_kernel::surface::thicken` `echoes_kernel::topology`

### Surface at a distance (`surface_offset`)

Copies faces of a body to a given distance. The new faces stay joined, also where flat, round and freely curved ones meet.

- Built: flat and round faces, several that meet; spline faces; borders that come to a sharp edge at a slant

**[Phone case](src/surfaces/surface_offset/phone_case.rs)** (`surface_offset_phone_case`). A case that fits because it is made from the phone. The back, the sides and the bevelled edges of the phone are taken as one surface and moved outwards by a small gap. The wall of the case is then added to that surface.

- Shows: flat and round faces, several that meet
- Settings: Gap between phone and case 0.5 to 4 mm; Wall of the case 1.5 to 4 mm; Bevel on the phone's edges 1 to 3.5 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::edge::chamfer` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::scale` `echoes_kernel::surface::offset` `echoes_kernel::surface::thicken` `echoes_kernel::topology` `echoes_kernel::turn`

**[Rowing boat with two skins](src/surfaces/surface_offset/rowing_boat.rs)** (`surface_offset_rowing_boat`). A wooden boat whose hull is a freely curved surface through four cross sections. The inner lining is that surface moved inwards, so the space between the two has the same width everywhere. The frames stand in this space.

- Shows: spline faces
- Settings: Space between hull and lining 3 to 7 mm; Width of the boat 64 to 90 mm; Frames 3 to 8; Share of the lining already fitted 0.2 to 0.8
- Calls: `echoes_kernel::measure` `echoes_kernel::solid::loft` `echoes_kernel::surface::offset` `echoes_kernel::topology`

**[Hot water tank](src/surfaces/surface_offset/water_tank.rs)** (`surface_offset_water_tank`). A tank with a heating coil, a layer of insulation and a thin metal jacket. The outside of the tank is taken as one surface. Moved outwards it says where the jacket goes, and the wall and the insulation are that surface made thick.

- Shows: flat and round faces, several that meet
- Settings: Thickness of the insulation 8 to 18 mm; Air gap under the jacket 2 to 6 mm; Radius of the tank 55 to 75 mm; Height of the straight part 80 to 160 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::solid::revolve` `echoes_kernel::solid::torus` `echoes_kernel::surface::offset` `echoes_kernel::surface::thicken` `echoes_kernel::topology`

**[Porch roof and its lining](src/surfaces/surface_offset/porch_roof.rs)** (`surface_offset_porch_roof`). A roof with one steep and one flat slope, and a gable that leans forward. The lining is the two faces of the roof moved inwards. At the ridge both new faces end where they cross; because their gable borders run at different slants, a small piece of free border stays along the ridge: the red step.

- Shows: borders that come to a sharp edge at a slant
- Settings: Distance of the lining 10 to 18 mm; Lean of the gable 30 to 45 deg; Pitch of the steep slope 52 to 65 deg; Pitch of the flat slope 15 to 30 deg
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::surface::offset` `echoes_kernel::topology`

### Thicken a surface to a solid (`thicken`)

Gives a surface body a wall thickness and so turns it into a solid: to one side of the surface or to both, over sharp folds and bent faces.

- Built: one side, both sides; closed or open sheets of several free faces with sharp folds

**[Solar wing that folds like a map](src/surfaces/thicken/folded_wing.rs)** (`thicken_folded_wing`). A small satellite carries a solar blanket in the Miura fold, which packs flat and opens in one pull. It is drawn as a thin sheet of parallelograms that meet four at a time. One step gives the whole sheet its thickness, and the folds stay sharp on both sides.

- Shows: one side, both sides; closed or open sheets of several free faces with sharp folds
- Settings: How far it is folded 10 to 65 deg; Thickness of the blanket 1 to 4 mm; Where the wall grows (to the front, to the back, half to each side); Rows of folds 3 to 6
- Calls: `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::surface::stitch_pieces` `echoes_kernel::surface::thicken`

**[Pleated lamp shade](src/surfaces/thicken/pleated_shade.rs)** (`thicken_pleated_shade`). A table lamp with a shade folded like paper. The shade is drawn as a surface without thickness: flat faces in a closed ring, with a ridge and a valley in turn. One step gives it a wall. The lower half of a second shade stands beside it, so that one looks onto the cut wall.

- Shows: one side, both sides; closed or open sheets of several free faces with sharp folds
- Settings: Pleats 8 to 22; Depth of the pleats 4 to 16 mm; Thickness of the wall 0.8 to 3.5 mm; Where the wall grows (outwards, inwards, half to each side); Width of the top to the bottom 0.4 to 1
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::cone` `echoes_kernel::solid::sphere` `echoes_kernel::surface::stitch_pieces` `echoes_kernel::surface::thicken`

**[Lounge chair in one wave](src/surfaces/thicken/wave_lounger.rs)** (`thicken_wave_lounger`). A garden lounger whose lying surface is one bent board: head rest, back, knee hump and foot lip. It is drawn as a thin surface, four curves pushed sideways, with a sharp fold where one curve meets the next. One step gives it a wall. A thin strip cut from the side floats in front.

- Shows: one side, both sides; closed or open sheets of several free faces with sharp folds
- Settings: Height of the knee hump 10 to 26 mm; Thickness of the board 2 to 6 mm; Where the wall grows (upwards, downwards, half to each side); Width of the chair 50 to 100 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::extrude` `echoes_kernel::surface::patches::whole` `echoes_kernel::surface::thicken`

**[Moulded shell chair](src/surfaces/thicken/moulded_chair.rs)** (`thicken_moulded_chair`). A chair whose seat and back are one moulded shell. It is drawn as a single free-form surface through a grid of points and cut to a curved outline with a waist. This thin surface gets the wall in one step.

- Shows: one side, both sides
- Settings: Thickness of the shell 2 to 5 mm; Where the wall grows (underneath, towards the sitter, half to each side); How far the back wraps around 4 to 18 mm; How deep the waist is 0 to 10 mm
- Calls: `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::solid::sphere` `echoes_kernel::surface::stitch_pieces` `echoes_kernel::surface::thicken` `echoes_kernel::surface::trim` `echoes_kernel::topology`

**[Wheelbarrow tray](src/surfaces/thicken/wheelbarrow.rs)** (`thicken_wheelbarrow`). The tray of a wheelbarrow is folded from one plate: a floor and four walls that lean outwards, the front one the most. It is drawn as a thin surface, five flat faces with sharp folds, and one step gives it the gauge of the plate.

- Shows: one side, both sides; closed or open sheets of several free faces with sharp folds
- Settings: Thickness of the plate 1 to 6 mm; Where the wall grows (outwards, inwards, half to each side); How far the front wall leans out 30 to 85 mm; How far the side walls lean out 8 to 40 mm; Depth of the tray 35 to 75 mm
- Calls: `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::solid::pipe` `echoes_kernel::solid::torus` `echoes_kernel::surface::thicken`

**[Football lantern](src/surfaces/thicken/lantern.rs)** (`thicken_lantern`). A table lantern shaped like a football: twelve pentagons and twenty hexagons, some of them left out as windows. It is drawn as a thin surface of flat faces, and one step gives it its wall, with a sharp mitre at every fold.

- Shows: one side, both sides; closed or open sheets of several free faces with sharp folds
- Settings: Which faces are windows (the pentagons, five hexagons, an open crown); Length of an edge 22 to 40 mm; Thickness of the wall 1 to 5 mm; Where the wall grows (inwards, outwards, half to each side)
- Calls: `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::solid::cone` `echoes_kernel::solid::sphere` `echoes_kernel::surface::thicken`

### Make a surface larger (`extend`)

Lets a surface go on beyond its free edges by a length: either in its own shape, so that an arc goes on as an arc and a ball as a ball, or straight on, smoothly where it ends.

- Built: in its own shape, or straight on; up to a given face

**[Three pendant lamps](src/surfaces/extend/pendant_lamps.rs)** (`extend_pendant_lamps`). The shade of the left lamp is a small cap of a ball. The other two begin with the same cap and make its rim longer. In the middle the surface goes on in its own shape, so the shade closes like a globe. On the right it goes straight on, so the shade flares out like a bell.

- Shows: in its own shape, or straight on
- Settings: Length that is added 20 to 50 mm; Radius of the ball 45 to 65 mm; How deep the first cap is 40 to 60 deg
- Calls: `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::cone` `echoes_kernel::solid::revolve` `echoes_kernel::solid::sphere` `echoes_kernel::surface::trim`

**[Two toboggans](src/surfaces/extend/toboggan.rs)** (`extend_toboggan`). A sledge of five slats that bend up a quarter circle at the front. The bent end is made longer. In its own shape it goes on around the same circle and curls back, as a classic toboggan does. Straight on it becomes a tall upright front.

- Shows: in its own shape, or straight on
- Settings: Way of going on (both side by side, in its own shape, straight on); Length that is added 60 to 220 mm; Radius of the bend 90 to 140 mm
- Calls: `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::extrude` `echoes_kernel::surface::thicken` `echoes_kernel::surface::trim`

**[Mould for a phone back](src/surfaces/extend/mould_parting.rs)** (`extend_mould_parting`). A mould block is parted along the curved back of a phone. The back alone is smaller than the block and could not cut it, so its surface is first made larger on all four sides. Then it splits the block into a lower and an upper half.

- Shows: in its own shape, or straight on
- Settings: Way of going on (straight on, in its own shape); Width of the added margin 22 to 40 mm; Radius of the curved back 70 to 140 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::extrude` `echoes_kernel::split::split` `echoes_kernel::surface::trim`

**[Tank with chute and duct](src/surfaces/extend/tank_chute.rs)** (`extend_tank_chute`). Only short stubs are drawn for the chute into a round tank and for the duct from its lid. Their plates then grow until they arrive: the chute at the curved wall of the tank, the duct at the slanted roof above. Each new border lies exactly in the face that it grew up to.

- Shows: up to a given face
- Settings: Chute off the middle of the tank 0 to 35 mm; Fall of the chute 15 to 35 deg; Slope of the roof 8 to 30 deg
- Calls: `echoes_kernel::measure` `echoes_kernel::solid::cuboid` `echoes_kernel::surface::extend_to` `echoes_kernel::surface::offset` `echoes_kernel::topology`

### Trim and untrim a surface (`trim_surface`)

Cuts a surface with planes, surfaces, solids or a sketch and keeps the pieces that you pick. Untrim does the opposite: it gives a face back its holes or its whole outline.

- Built: trim by a plane, a surface, a body or a sketch, and pick the pieces; take away holes and outer borders (untrim); cut by several solids, together or in turn

**[Welding mask](src/surfaces/trim_surface/mask.rs)** (`trim_surface_mask`). A mask shell cut out of a half round wall of surface. A sketch gives its outline and its window, a curved surface parts the two colours, round drills cut the air holes all at once and a plane cuts the top off flat. The piece cut out of the window becomes the tinted glass that flips up.

- Shows: trim by a plane, a surface, a body or a sketch, and pick the pieces; cut by several solids, together or in turn
- Settings: Glass flipped up 0 to 95 deg; Width of the window 90 to 130 mm; Air holes in each row 2 to 5; Height of the flat top 270 to 300 mm
- Calls: `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::cone` `echoes_kernel::solid::extrude` `echoes_kernel::solid::torus` `echoes_kernel::surface::offset` `echoes_kernel::surface::trim` `echoes_kernel::topology` `echoes_kernel::turn`

**[Lantern lamp shade](src/surfaces/trim_surface/lamp.rs)** (`trim_surface_lamp`). A table lamp whose shade is a round brass wall of surface. It is cut three times in turn, and each time many solids cut together: drills for the scalloped edge, window punches, then drills for the star holes.

- Shows: trim by a plane, a surface, a body or a sketch, and pick the pieces; cut by several solids, together or in turn
- Settings: Arched windows 5 to 8; Width of a window 28 to 46 mm; Radius of the star holes 5 to 11 mm; Radius of the scallops 10 to 22 mm
- Calls: `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::cone` `echoes_kernel::solid::extrude` `echoes_kernel::solid::sphere` `echoes_kernel::surface::trim` `echoes_kernel::turn`

**[Car door skin](src/surfaces/trim_surface/door.rs)** (`trim_surface_door`). A car door skin with holes punched in it by mistake, and the same skin whole again. Untrim takes away only the damage and leaves the window and the handle opening. Untrim of all borders gives back the plain curved blank from which such a skin is pressed.

- Shows: trim by a plane, a surface, a body or a sketch, and pick the pieces; take away holes and outer borders (untrim); cut by several solids, together or in turn
- Settings: Punctures in the damaged door 1 to 5; Size of the punctures 20 to 55 mm; What the repair closes (the damage only, every hole); Margin of the blank 20 to 120 mm
- Calls: `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::cone` `echoes_kernel::solid::extrude` `echoes_kernel::surface::trim` `echoes_kernel::surface::untrim` `echoes_kernel::topology`

### Sew surfaces together and take them apart (`stitch`)

Sews single surfaces along their borders: to a closed solid when no border is left open, else to one surface body. The other way round it takes single faces out of a body.

- Built: to a closed solid, within a limit; to an open surface body; single faces out of a body (unstitch)

**[Model boat sewn from its panels](src/surfaces/stitch/dinghy.rs)** (`stitch_dinghy`). The hull of a model boat is cut as single panels: two bottom boards, two side boards, the stern, the bow, the deck with its opening, and the walls and floor of the cockpit. Sewing joins them into one closed solid, even though the deck was cut a little too small.

- Shows: to a closed solid, within a limit; to an open surface body
- Settings: Deck cut too small by 0 to 1.5 mm; Sewing limit: widest gap to close 0 to 2 mm; Width of the hull 130 to 180 mm; Depth of the cockpit 10 to 32 mm
- Calls: `echoes_kernel::measure` `echoes_kernel::solid::extrude` `echoes_kernel::surface::ruled_between` `echoes_kernel::surface::stitch`

**[Wheelbarrow tray sewn from five sheets](src/surfaces/stitch/barrow.rs)** (`stitch_barrow`). The tray of a wheelbarrow is cut from flat sheet: a floor, two sides, a nose and a back. Sewing makes one surface body of them, open at the top. Its free border is where the rim tube goes.

- Shows: to an open surface body
- Settings: Length of the floor 220 to 320 mm; How far the walls lean out 25 to 85 mm; Height of the tray 80 to 150 mm
- Calls: `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::torus` `echoes_kernel::surface::stitch` `echoes_kernel::turn`

**[Ball lamp with panes taken out](src/surfaces/stitch/lantern.rs)** (`stitch_lantern`). A ball lamp is made of twelve five-sided and twenty six-sided flat panes. The panes that face you are taken out of the closed body, to get at the bulb. Each comes out as a surface of its own, and the rest stays together in one piece.

- Shows: single faces out of a body (unstitch); to a closed solid, within a limit
- Settings: Panes taken out 1 to 9; How far from the lamp they are set down 0 to 60 mm; Side of a pane 32 to 46 mm
- Calls: `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::sphere` `echoes_kernel::surface::stitch` `echoes_kernel::surface::thicken` `echoes_kernel::surface::unstitch` `echoes_kernel::topology` `echoes_kernel::turn`

### Turn a surface around (`reverse`)

Makes the other side of a surface body its front. Nothing moves, but whatever follows the front from then on, such as giving the surface a thickness, goes to the other side.

- Built: the other side becomes the front

**[Bearing bush or wear sleeve from one surface](src/surfaces/reverse/bush.rs)** (`reverse_bush`). A surface with a collar is drawn at exactly the size of a fit. Thickened as it is, it grows outwards: a sleeve that slides over a shaft. Turned around first, the same surface grows inwards: a bush that slides into a bore.

- Shows: the other side becomes the front
- Settings: Diameter of the fit 44 to 80 mm; Thickness of the part 3 to 8 mm; Width of the collar 10 to 22 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::revolve` `echoes_kernel::surface::reverse` `echoes_kernel::surface::thicken`

**[Waving flag, printed on its front](src/surfaces/reverse/flag.rs)** (`reverse_flag`). A flag is drawn as one waving surface. The red print is laid onto its front and the white cloth onto its back, both as thin layers. Turning the surface around first swaps the two, without moving anything.

- Shows: the other side becomes the front
- Settings: Radius of the waves 55 to 95 mm; Height of the flag 90 to 160 mm; Thickness of each layer 1 to 4 mm; Turn the left flag around too on or off
- Calls: `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::extrude` `echoes_kernel::solid::sphere` `echoes_kernel::surface::reverse` `echoes_kernel::surface::thicken`

**[Solar panels that were drawn upside down](src/surfaces/reverse/solar.rs)** (`reverse_solar`). Each panel is one flat surface. The dark cells are built on its front and the metal back behind it. Some panels were drawn with their front facing the ground, so their cells end up underneath until they are turned around.

- Shows: the other side becomes the front
- Settings: Panels drawn upside down 1 to 4; Tilt of the panels 20 to 55 deg; Thickness of the cell layer 2 to 6 mm
- Calls: `echoes_kernel::measure` `echoes_kernel::surface::reverse` `echoes_kernel::surface::stitch_pieces` `echoes_kernel::surface::thicken`

### Surface through points or curves (`surface_through`)

Lays one smooth surface through a grid of points or a net of curves, near a function, or near points that lie without any order.

- Built: through a grid of points, open or closed; near a function; through a net of curves (Gordon); near points without an order, within a tolerance

**[Skateboard deck through a grid of points](src/surfaces/surface_through/deck.rs)** (`surface_through_deck`). The shape of a skateboard deck is given as heights and widths at thirteen places along it, five points at each. The operation lays one smooth surface through this open grid of 65 points. A second surface 4 mm lower closes it to a solid, and trucks and wheels are set under it.

- Shows: through a grid of points, open or closed
- Settings: Height of the nose 4 to 22 mm; Height of the tail 4 to 22 mm; Hollow across the deck 0 to 6 mm; Width of the deck 46 to 66 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join`

**[Ribbed bottle through rings of points](src/surfaces/surface_through/bottle.rs)** (`surface_through_bottle`). A bottle is given as rings of points at ten heights. The operation lays one smooth surface through them. The grid is closed around, so that the surface meets itself without a seam that one could see, and it is open at the foot and at the neck. The ribs twist because each ring is turned a little further than the one below.

- Shows: through a grid of points, open or closed
- Settings: Ribs around 3 to 6; Depth of the ribs 0 to 0.2; Twist of the ribs 0 to 90 deg
- Calls: `echoes_kernel::cut`

**[Egg tray near a wave function](src/surfaces/surface_through/egg_tray.rs)** (`surface_through_egg_tray`). An egg tray is a wave in two directions: round hills with a cup between each four. The operation takes this function and makes a surface near it, as a spline whose control points lie on the function. Such a surface never swings beyond the values of the function, so the hills are a little lower and the cups less deep.

- Shows: near a function
- Settings: Height of the wave 8 to 11 mm; Cups along 3 to 4; Parts per half wave 2 to 3
- Calls: `echoes_kernel::measure` `echoes_kernel::solid::revolve`

**[Computer mouse from a net of curves](src/surfaces/surface_through/mouse.rs)** (`surface_through_mouse`). The top of a mouse is drawn as three curves along it and five curves across it, like the ribs of a basket. The operation lays one surface through the whole net (a Gordon surface). A second net inside makes it a shell, with a slot for the wheel and a slit between the two buttons, on a flat base.

- Shows: through a net of curves (Gordon)
- Settings: Height of the hump 30 to 48 mm; Bulge of the sides 30 to 44 mm; Waist where the thumb rests 24 to 38 mm
- Calls: `echoes_kernel::common` `echoes_kernel::cut` `echoes_kernel::surface::patches::through_net` `echoes_kernel::surface::patches::whole`

**[Theatre mask from scattered points](src/surfaces/surface_through/mask.rs)** (`surface_through_mask`). A scanner gives points on a face in no order. The operation lays the smoothest surface that passes every one of them within the tolerance. A second surface behind it makes it solid. It is cut to the outline of a mask and given two eye holes. A tight tolerance keeps the nose and the lips, a wide one smooths them away.

- Shows: near points without an order, within a tolerance
- Settings: Tolerance 0.5 to 2 mm; Scanned points 300 to 600; Height of the nose 6 to 14 mm
- Calls: `echoes_kernel::common` `echoes_kernel::cut` `echoes_kernel::solid::cone` `echoes_kernel::solid::extrude` `echoes_kernel::surface::patches::near_points`

## Patterns and places

### Pattern in rows (`pattern_row`)

Repeats a body, a step or some faces in straight rows: in one, two or three directions, by the distance from copy to copy or by the length of the whole row.

- Built: one direction; two directions; symmetric, odd number; symmetric, even number; single copies left out; of features and of faces instead of bodies; two directions at any angle; three directions in space; by total length

**[Column radiator](src/patterns/pattern_row/radiator.rs)** (`pattern_row_radiator`). A heating radiator is one cast section, repeated until the wall below the window is filled. Only the blue section on the right is drawn: a row behind each other makes its tubes, and a second row makes the radiator. The second row is given by its total length, so the gap follows from the number of sections.

- Shows: one direction; symmetric, odd number; symmetric, even number; by total length
- Settings: Sections 6 to 14; From the first section to the last 480 to 700 mm; Tubes behind each other 2 to 4; Height 250 to 600 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::pattern::copies` `echoes_kernel::pattern::joined` `echoes_kernel::pattern::rows` `echoes_kernel::solid::cone`

**[Pocket calculator](src/patterns/pattern_row/calculator.rs)** (`pattern_row_calculator`). The keys of a calculator stand in columns and rows. One key is drawn, at the top left; the pattern places the others. Where the long key and the tall one need the room of two, single copies are left out. The same list of places repeats the well around the key, which is a step in the case and not a body.

- Shows: two directions; single copies left out; of features and of faces instead of bodies
- Settings: Columns 4 to 6; Rows 5 to 7; From key to key 16 to 22 mm; Height of the keys above the case 0 to 30 mm; Large keys on or off
- Calls: `echoes_kernel::cut` `echoes_kernel::edge::fillet` `echoes_kernel::moved` `echoes_kernel::pattern::copies` `echoes_kernel::pattern::repeated` `echoes_kernel::pattern::repeated_faces` `echoes_kernel::pattern::rows` `echoes_kernel::pattern::without` `echoes_kernel::topology`

**[Stack of bottle crates](src/patterns/pattern_row/bottle_crates.rs)** (`pattern_row_bottle_crates`). One bottle fills a whole stack: a row to the left, a row to the back and a row down make a block of copies in one step. The bottles that somebody took from the top crate are single copies left out. The crates are made in the same way, with one cell that is cut again and again in two rows.

- Shows: three directions in space; single copies left out; two directions; of features and of faces instead of bodies
- Settings: Bottles side by side 3 to 6; Bottles behind each other 2 to 5; Crates 1 to 4; From crate to crate 236 to 400 mm; Bottles taken out of the top crate 0 to 5
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::pattern::copies` `echoes_kernel::pattern::grid` `echoes_kernel::pattern::repeated` `echoes_kernel::pattern::rows` `echoes_kernel::pattern::without` `echoes_kernel::solid::revolve`

**[Table-top billiards](src/patterns/pattern_row/billiard_rack.rs)** (`pattern_row_billiard_rack`). Balls lie closest when each one touches six others. Two rows with 60 degrees between them do that. They make a slanted square of places, and the half that lies beyond the triangle is left out. The wooden rack follows the corners of the pattern.

- Shows: two directions at any angle; two directions; single copies left out
- Settings: Balls on each side 3 to 6; Angle between the two rows 60 to 90 deg; Gap between the balls 0.5 to 6 mm; Height of the rack 0 to 40 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::intersect` `echoes_kernel::moved` `echoes_kernel::pattern::copies` `echoes_kernel::pattern::rows` `echoes_kernel::pattern::without` `echoes_kernel::solid::cone` `echoes_kernel::solid::cuboid` `echoes_kernel::solid::sphere` `echoes_kernel::turn`

### Pattern around an axis (`pattern_circle`)

Repeats a body, a step or some faces around an axis: over a full turn or a part of it, turning with it or staying upright, and also upwards as on a staircase.

- Built: full turn, part of a turn, symmetric; copies that keep their direction; of features and of faces instead of bodies; full turn; part of a turn, one side; part of a turn, symmetric; on a staircase

**[Ferris wheel](src/patterns/pattern_circle/ferris_wheel.rs)** (`pattern_circle_ferris_wheel`). Two patterns around the same axle. The spokes and pins turn with the wheel: each copy is turned as far as it has gone around. The cabins are copies that keep their direction: they travel on the same circle and always hang straight down, as the real ones do.

- Shows: full turn, part of a turn, symmetric; full turn; copies that keep their direction
- Settings: Cabins 6 to 16; Turn of the wheel 0 to 90 deg; Radius of the wheel 170 to 230 mm
- Calls: `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::pattern::circle` `echoes_kernel::pattern::circle_level` `echoes_kernel::pattern::copies` `echoes_kernel::pattern::joined` `echoes_kernel::solid::cone` `echoes_kernel::solid::revolve` `echoes_kernel::turn`

**[Spiral staircase](src/patterns/pattern_circle/spiral_stair.rs)** (`pattern_circle_spiral_stair`). A staircase in the least room: one step around a column, then the same step again, turned and lifted. The posts of the railing and the pieces of the handrail are copied with the same places, so they always fit their steps.

- Shows: on a staircase
- Settings: Steps 8 to 18; Turn from step to step 18 to 30 deg; Rise from step to step 150 to 210 mm; Turns to the right on the way up on or off
- Calls: `echoes_kernel::measure` `echoes_kernel::pattern::copies` `echoes_kernel::pattern::screw`

**[Alloy car wheel](src/patterns/pattern_circle/car_wheel.rs)** (`pattern_circle_car_wheel`). Only one window between two spokes is cut, and only one bolt hole is drilled. The window is repeated by its faces, so nobody has to remember how it was made; the bolt hole is repeated as a cut with its tool. The tread blocks of the tyre are a third pattern around the same axle.

- Shows: full turn; of features and of faces instead of bodies
- Settings: Spokes 5 to 9; Width of a spoke 18 to 34 mm; Wheel bolts 4 to 6
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::pattern::circle` `echoes_kernel::pattern::copies` `echoes_kernel::pattern::repeated` `echoes_kernel::pattern::repeated_faces` `echoes_kernel::solid::revolve` `echoes_kernel::topology`

**[Pressure gauge](src/patterns/pattern_circle/pressure_gauge.rs)** (`pattern_circle_pressure_gauge`). A dial with a needle. The large marks are one mark at the top, repeated to both sides of it: the pattern is symmetric. The small marks and the red field start at one end of the scale and run to one side, so their angle has a sign. The screws of the rim go all the way round.

- Shows: full turn, part of a turn, symmetric; part of a turn, symmetric; part of a turn, one side; full turn
- Settings: Angle of the whole scale 180 to 300 deg; Large marks on each side of the middle one 2 to 5; Small steps between two large marks 2 to 8; Reading of the needle (0 to 100) 0 to 100 mm
- Calls: `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::pattern::circle` `echoes_kernel::pattern::copies` `echoes_kernel::pattern::without` `echoes_kernel::solid::revolve` `echoes_kernel::turn`

### Pattern along a path (`pattern_path`)

Repeats a body along a curve or a chain of edges, with the copies either turning with the path or keeping the direction of the original.

- Built: along a curve or a chain of edges, turning with it or not

**[Toy railway](src/patterns/pattern_path/toy_railway.rs)** (`pattern_path_toy_railway`). A closed track of straight and curved pieces, with a dent in one side. Only one sleeper and one wagon are made: the others are copies along the middle line of the track, and each turns as the line does.

- Shows: along a curve or a chain of edges, turning with it or not
- Settings: Depth of the dent 30 to 100 mm; Wanted space between sleepers 16 to 36 mm; Wagons 1 to 5; Where the engine is, along the track 0 to 1400 mm
- Calls: `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::pattern::along` `echoes_kernel::pattern::copies` `echoes_kernel::solid::cone`

**[Bucket elevator](src/patterns/pattern_path/bucket_elevator.rs)** (`pattern_path_bucket_elevator`). An endless chain over two wheels carries buckets up. The same path is used twice: the links of the chain are copies that turn with it, and the buckets are copies that keep their direction, so that nothing falls out when they go over the top.

- Shows: along a curve or a chain of edges, turning with it or not
- Settings: From wheel to wheel 280 to 460 mm; Buckets 6 to 11; Run of the chain 0 to 200 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::pattern::along` `echoes_kernel::pattern::copies`

**[Garden fence](src/patterns/pattern_path/garden_fence.rs)** (`pattern_path_garden_fence`). A pointed picket stands at the edge of the lawn, and copies of it follow the whole edge: the path is not drawn but taken from the lawn itself, as the chain of its edges. Each picket turns with the edge, so the flat side faces out everywhere. Where the gate is, copies are left out.

- Shows: along a curve or a chain of edges, turning with it or not
- Settings: Radius of the corners of the lawn 100 to 330 mm; Wanted space between pickets 40 to 80 mm; Width of the gate 150 to 320 mm; How far the gate stands open 0 to 100 deg
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::pattern::along` `echoes_kernel::pattern::copies` `echoes_kernel::pattern::without` `echoes_kernel::solid::cone` `echoes_kernel::topology` `echoes_kernel::turn`

### Mirror (`mirror`)

Makes the mirror image of a body, a step or some faces at a plane, as a body of its own or joined to the original in one step.

- Built: bodies at a plane; features and faces; joined to the original in one step; bodies

**[Pliers](src/patterns/mirror/pliers.rs)** (`mirror_pliers`). Both halves of a pair of pliers have the same outline, so only one is drawn. It is mirrored from left to right, which gives the shape of the other. A second mirror, from front to back, moves the thinned joint to the other side, so that the two halves lie into each other. Then both turn about the rivet.

- Shows: bodies; bodies at a plane
- Settings: Each half turned open by 0 to 14 deg; Thickness 8 to 16 mm; Diameter of the rivet 8 to 14 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::mirror` `echoes_kernel::moved` `echoes_kernel::pattern::copies` `echoes_kernel::turn`

**[Gearbox housing](src/patterns/mirror/gear_housing.rs)** (`mirror_gear_housing`). The casing of a small gearbox is the same on both sides of its middle. Only the side with one wall, two bearing seats, ribs, a foot and half the flange is modelled. The mirror joins it to its image at once: one solid, without a wall or a seam in the middle.

- Shows: joined to the original in one step; bodies at a plane; bodies
- Settings: Half the width of the casing 55 to 95 mm; Thickness of the walls 8 to 15 mm; Ribs below each bearing seat 1 to 3
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::pattern::mirrored`

**[Butterfly brooch](src/patterns/mirror/butterfly.rs)** (`mirror_butterfly`). Only the right wing is designed. The mirror joins it to the left one into a single plate. Then round seats for coloured stones are sunk into the right wing alone, and the mirror repeats those faces on the left: nothing has to be remembered about how they were made.

- Shows: features and faces; joined to the original in one step; bodies at a plane
- Settings: Stones on each wing 1 to 5; Radius of the largest stone 7 to 11 mm; Thickness of the wings 4 to 8 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::mirror` `echoes_kernel::pattern::copies` `echoes_kernel::pattern::mirrored` `echoes_kernel::pattern::repeated_faces` `echoes_kernel::solid::cone` `echoes_kernel::topology`

### Move and turn (`move`)

Puts a body somewhere else by a matrix, such as a turn about an axis, or leaves it and makes a moved copy; solids and surface bodies alike.

- Built: by a matrix, around an axis; copy; from point to point, two points on two points, align faces; surface bodies: move, turn, mirror, scale, repeat

**[Robot arm](src/patterns/move_body/robot_arm.rs)** (`move_robot_arm`). An arm with four joints. Its parts are modelled in one straight pose. Each is then moved by one matrix: the turn of its own joint, followed by the turns of all joints below it. The gripper ends up where the angles say, and a formula with those angles gives the same place.

- Shows: by a matrix, around an axis
- Settings: Turn of the base -90 to 90 deg; Shoulder -30 to 50 deg; Elbow 0 to 90 deg; Wrist -45 to 45 deg
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::cone` `echoes_kernel::turn`

**[Scissor lift](src/patterns/move_body/scissor_lift.rs)** (`move_scissor_lift`). A lifting table stands on crossed bars. One bar is drawn lying flat; all the others are copies of it, turned about the same axis by the same angle, one way or the other, and put into their places. The height of the table follows from that angle alone.

- Shows: copy; by a matrix, around an axis
- Settings: Angle of the bars 12 to 58 deg; Stages 1 to 4; Length of a bar between its pins 220 to 340 mm
- Calls: `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::turn`

**[Falling dominoes](src/patterns/move_body/dominoes.rs)** (`move_dominoes`). A row of dominoes is just running over. Only one is made, standing at the start. The others are copies: those that still stand are only shifted along the row, those that fall are also turned about their front edge, each just so far that it leans on the next one.

- Shows: copy; by a matrix, around an axis
- Settings: Dominoes 8 to 20; How many have started to fall 0 to 8; From one domino to the next 28 to 46 mm; Turn of the row on the table 0 to 60 deg
- Calls: `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::pattern::copies` `echoes_kernel::turn`

**[Tents, parasol and bunting](src/patterns/move_body/camp.rs)** (`move_camp`). All the cloth here consists of surfaces without thickness. Half a tent is mirrored into a whole one, the small tent is the large one scaled, turned and moved, one gore is repeated around the pole of the parasol, and one flag along a string.

- Shows: surface bodies: move, turn, mirror, scale, repeat
- Settings: Size of the small tent 0.4 to 0.7; Pairs of gores on the parasol 3 to 7; Flags 8 to 18; Turn of the small tent -10 to 70 deg
- Calls: `echoes_kernel::measure` `echoes_kernel::mirror` `echoes_kernel::moved` `echoes_kernel::pattern::circle` `echoes_kernel::pattern::copies` `echoes_kernel::pattern::rows` `echoes_kernel::scale` `echoes_kernel::solid::cone` `echoes_kernel::solid::revolve` `echoes_kernel::surface::patch` `echoes_kernel::turn`

**[Finger post](src/patterns/move_body/signpost.rs)** (`move_signpost`). A finger post built from parts that lie ready on the ground. The cap is moved from point to point, each brace is laid with its two ball centres on two points, and each board is brought with its back face against a face of the post, screw hole on screw hole, and turned about it.

- Shows: from point to point, two points on two points, align faces
- Settings: Boards 2 to 4; Tilt of the boards -10 to 10 deg; Parts held off their places 0 to 40 mm; Feet of the braces from the middle 44 to 62 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::helpers::align` `echoes_kernel::helpers::from_point_to_point` `echoes_kernel::helpers::two_points` `echoes_kernel::join` `echoes_kernel::moved` `echoes_kernel::solid::extrude` `echoes_kernel::solid::sphere` `echoes_kernel::topology`

### Scale (`scale`)

Makes a body larger or smaller by one factor about a point that stays. Every length changes by the factor, every area by its square and every volume by its cube. With a factor of its own along each direction, circles become ellipses.

- Built: evenly, smaller, or up to 1.25 times as large; evenly, curved bodies more than 1.25 times as large; unevenly: cylinders become elliptical, faces become splines

**[Nesting dolls](src/patterns/scale/dolls.rs)** (`scale_dolls`). A set of hollow dolls, each one inside the next larger one. Only the largest doll is drawn, with dress, shawl, face and eyes; every other one is the same doll scaled down by one factor. The hollow inside is a scaled copy of the doll as well. One set has a wedge cut away to show how they sit in each other.

- Shows: evenly, smaller, or up to 1.25 times as large
- Settings: Size of a doll beside the next larger one 0.6 to 0.75; Dolls 3 to 5; A second set, nested and cut open on or off
- Calls: `echoes_kernel::common` `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::scale`

**[Set of spanners](src/patterns/scale/spanners.rs)** (`scale_spanners`). Spanners of growing sizes, each with its own nut, hang on a wooden rail. One spanner with its nut is drawn. Every other one is that pair scaled about the middle of the ring, then moved to its peg. Widths, lengths and thickness all change by the same factor.

- Shows: evenly, smaller, or up to 1.25 times as large
- Settings: Size of the first spanner, as drawn is 1 0.8 to 1.25; Size of a spanner beside the one to its left 0.7 to 0.9; Spanners 3 to 7
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::scale`

**[Pagoda](src/patterns/scale/pagoda.rs)** (`scale_pagoda`). A tower whose storeys grow smaller towards the top. The lowest storey is drawn. Every other one is that storey scaled about one point high above the tower, the tip of the spire. Scaling about this point puts each storey exactly on the one below, without moving it.

- Shows: evenly, smaller, or up to 1.25 times as large
- Settings: Size of a storey beside the one below 0.65 to 0.85; Storeys 3 to 7; Lines to the point that stays on or off
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::scale` `echoes_kernel::solid::cone` `echoes_kernel::solid::extrude`

**[Oval soap dishes](src/patterns/scale/stretched_dishes.rs)** (`scale_stretched_dishes`). A round dish turned from one outline is stretched to an oval: round walls become elliptical ones and the slanted ones spline surfaces. A tray is the same oval dish made larger, and the cake of soap is a round one with soft edges brought to an oval.

- Shows: unevenly: cylinders become elliptical, faces become splines; evenly, curved bodies more than 1.25 times as large
- Settings: Length of the small dish 70 to 110 mm; Width of the small dish 48 to 78 mm; Size of the tray beside the dish 1.3 to 2
- Calls: `echoes_kernel::deform::transformed` `echoes_kernel::edge::fillet` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::cone` `echoes_kernel::solid::resized` `echoes_kernel::solid::revolve` `echoes_kernel::topology`

**[Ball bearing at 1:1, 3:1 and 10:1](src/patterns/scale/bearing.rs)** (`scale_bearing`). A small ball bearing, 4 mm bore and 13 mm across, is drawn once at its real size. A model for a lesson is the same bearing scaled up: the grooves and the balls grow with it and stay round.

- Shows: evenly, curved bodies more than 1.25 times as large
- Settings: Size of the large model 5 to 12; Balls 6 to 9; Cut a quarter out of the rings on or off
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::scale` `echoes_kernel::solid::revolve` `echoes_kernel::solid::sphere`

**[Oval table lamp](src/patterns/scale/lamp.rs)** (`scale_lamp`). A round table lamp, turned from its outlines, is made wider and narrower at the same time. The oval lamp is the same lamp with other factors along x and y: circles become ellipses, the round walls of the foot and the shade become free surfaces, and the volume grows by the product of the factors.

- Shows: unevenly: cylinders become elliptical, faces become splines
- Settings: Factor along the width 1.2 to 1.8; Factor along the depth 0.55 to 0.9; Factor along the height 0.85 to 1.2; The round lamp beside it on or off
- Calls: `echoes_kernel::deform::scale_along` `echoes_kernel::deform::transformed` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::revolve` `echoes_kernel::solid::sphere` `echoes_kernel::solid::torus`

### Lay parts out on a plate (`arrange`)

Lays flat parts out on a plate as laser, water jet and router cutting need it. Parts keep their true outlines: they are turned as allowed, keep a gap to each other and to the edge, and small ones go into the holes and bays of large ones. Boxes are packed into a larger box in the same way. What one plate or box does not hold goes on the next one.

- Built: outlines or boxes packed on a plane or in a box, with a gap

**[Laser-cut plate](src/patterns/arrange/laser_plate.rs)** (`arrange_laser_plate`). Flanges, gears, angle brackets, gussets, tabs and washers on one strip of 6 mm steel. The outlines are laid out as they are: the small parts go into the bores of the flanges and into the bays of the brackets. What is left of the strip is shown as the skeleton with a cut slot around every part.

- Shows: outlines or boxes packed on a plane or in a box, with a gap
- Settings: Gap between the parts 3 to 9 mm; Angle brackets 2 to 6; Washers 4 to 12; Parts may be turned by quarters on or off; Height of the cut parts over the skeleton 0 to 40 mm
- Calls: `echoes_kernel::area::cut` `echoes_kernel::area::join` `echoes_kernel::arrange::arrange` `echoes_kernel::arrange::turns_every` `echoes_kernel::measure` `echoes_kernel::moved`

**[Flat-pack chair on plywood sheets](src/patterns/arrange/chair_sheets.rs)** (`arrange_chair_sheets`). A child's chair of 12 mm plywood: two sides, a seat, two rails, two back boards and eight wedges that hold the tongues. The router cuts them from half sheets of 800 x 600 mm; one sheet is not enough, so a second one is opened. The long sides interlock, one upright and one upside down.

- Shows: outlines or boxes packed on a plane or in a box, with a gap
- Settings: Chairs 1 to 2; Width of the router bit 6 to 10 mm; Height of the cut parts over the offcuts 0 to 40 mm
- Calls: `echoes_kernel::area::cut` `echoes_kernel::area::join` `echoes_kernel::arrange::arrange` `echoes_kernel::arrange::turns_every` `echoes_kernel::moved`

**[Delivery van with a trailer](src/patterns/arrange/parcel_van.rs)** (`arrange_parcel_van`). Cartons of six sizes are packed into the cargo room of a van, and what finds no room there goes into the trailer. Every carton stands on the floor or on others, nothing stands on the glassware, and between neighbours a gap stays free. What finds no room waits on the road behind.

- Shows: outlines or boxes packed on a plane or in a box, with a gap
- Settings: Cartons, as a share of the order 0.6 to 1.15; Gap between cartons and to the walls 2 to 20 mm; Cartons may lie on their sides on or off; Nothing stands on the glassware on or off
- Calls: `echoes_kernel::arrange::arrange_boxes` `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved`

### Helping planes, axes and points (`construction`)

Planes, axes and points that are no part of any body, only a help: they are placed beside a face, turned around a line, laid through points or across a path, and bodies are then built on them.

- Built: plane beside a plane or face; plane turned around a line; plane through three points; plane by a point and a direction; axis by a line; plane in the middle between two faces, through two edges; plane touching a round face, at an angle or at a point; plane across a path at a distance; axis where two planes meet, axis square to a face at a point; axis of a cylinder, cone or ring; point at a corner, where two edges, three planes, or an edge and a plane meet; centre of a circle, ball or ring

**[Bent pipe with a flange joint](src/patterns/construction/flange.rs)** (`construction_flange`). A pipe line is parted at a chosen distance along its way. A plane across the path there carries the first flange. A second plane beside its face carries the gasket, and one more the second flange. Each bolt hole is drilled along an axis that stands square to a flange face at a point.

- Shows: plane across a path at a distance; plane beside a plane or face; axis where two planes meet, axis square to a face at a point
- Settings: Joint, along the pipe from its start 40 to 165 mm; Bend of the pipe 30 to 90 deg; Joint pulled apart by 8 to 40 mm; Bolts 3 to 8
- Calls: `echoes_kernel::hole::hole` `echoes_kernel::measure` `echoes_kernel::solid::pipe` `echoes_kernel::topology`

**[Bird house](src/patterns/construction/birdhouse.rs)** (`construction_birdhouse`). A nesting box built on helping geometry. Each roof plane is a level plane turned around a line, the top edge of a side wall. Where the two planes meet lies the axis of the ridge. The entrance is drilled along an axis square to the front, and the perch lies on an axis given by a line.

- Shows: plane turned around a line; plane beside a plane or face; axis by a line; axis where two planes meet, axis square to a face at a point
- Settings: Pitch of the roof 28 to 55 deg; Width of the house 70 to 110 mm; Height of the side walls 70 to 110 mm; Show the two roof planes on or off
- Calls: `echoes_kernel::cut` `echoes_kernel::hole::hole` `echoes_kernel::measure` `echoes_kernel::topology` `echoes_kernel::turn`

**[Solar panel on three posts](src/patterns/construction/solar.rs)** (`construction_solar`). Three posts stand on three stones, and their tops are three points. The panel is built on the one plane through them, so it rests on all three whatever their lengths are. A second plane, given by a point and the direction of the sun, shows how the panel would have to stand to face the sun squarely.

- Shows: plane through three points; plane by a point and a direction; axis by a line
- Settings: Top of the left post 35 to 70 mm; Top of the right post 35 to 70 mm; Top of the back post 80 to 125 mm; Height of the sun above the ground 20 to 70 deg
- Calls: `echoes_kernel::solid::cone`

**[Oil tank with its ports](src/patterns/construction/oil_tank.rs)** (`construction_oil_tank`). A welded tank of a cone, a shell and a dome. A plane that touches the shell at an angle carries the filler port, one that touches the cone the drain, and one that touches the dome at a point the breather nozzle. The axes of its round faces and the centres of dome, ring and flange are found from the faces.

- Shows: plane touching a round face, at an angle or at a point; axis of a cylinder, cone or ring; point at a corner, where two edges, three planes, or an edge and a plane meet; centre of a circle, ball or ring
- Settings: Filler port, angle around the shell -50 to 50 deg; Height of the filler port 62 to 75 mm; Nozzle, tilt from the top of the dome 0 to 28 deg; Height of the stiffening ring 100 to 118 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::helpers::axis_of` `echoes_kernel::helpers::axis_square_to` `echoes_kernel::helpers::centre_of` `echoes_kernel::helpers::centre_of_curve` `echoes_kernel::helpers::plane_beside` `echoes_kernel::helpers::touching` `echoes_kernel::helpers::touching_at_angle` `echoes_kernel::join` `echoes_kernel::moved` `echoes_kernel::solid::half_space` `echoes_kernel::solid::revolve` `echoes_kernel::solid::torus` `echoes_kernel::topology`

**[Truss node with a gusset plate](src/patterns/construction/truss_node.rs)** (`construction_truss_node`). Two square struts rise from a square chord. A gusset plate sits slotted into them, in the plane in the middle of the chord. Its corners are found where edges and planes meet, and a tie plate rests on the two highest edges of the struts.

- Shows: plane in the middle between two faces, through two edges; point at a corner, where two edges, three planes, or an edge and a plane meet; centre of a circle, ball or ring
- Settings: Angle of the left strut 38 to 65 deg; Angle of the right strut 38 to 65 deg; Height of the gusset over the chord 40 to 70 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::helpers::centre_of_curve` `echoes_kernel::helpers::corner_near` `echoes_kernel::helpers::middle_plane` `echoes_kernel::helpers::plane_beside` `echoes_kernel::helpers::plane_of_two_lines` `echoes_kernel::helpers::where_edge_meets` `echoes_kernel::helpers::where_edges_meet` `echoes_kernel::helpers::where_planes_meet` `echoes_kernel::solid::half_space` `echoes_kernel::topology`

### Copies on given places (`pattern_places`)

Copies a body to places that are given one by one: on points, into frames that turn it, on the points of a grid or at random inside an outline, one pattern on each copy of another, and with a size or an angle that changes from copy to copy.

- Built: on given points; turned into given frames; square grid inside an outline; hexagonal grid inside an outline; at random inside an outline; pattern of a pattern; size changes from copy to copy; angle changes from copy to copy

**[Sunflower](src/patterns/pattern_places/sunflower.rs)** (`pattern_places_sunflower`). The head of a sunflower. One seed is drawn in the middle. The others are copies on the points of a golden spiral, each a little larger and turned further than the one before. One petal is copied into frames that point outwards and lean forwards, and the two leaves are copied into frames too.

- Shows: on given points; turned into given frames; size changes from copy to copy; angle changes from copy to copy
- Settings: Seeds 60 to 240; Outer seed beside the middle one 1.6 to 2.4; Each seed turned further by 0 to 59 deg; Petals in each ring 12 to 21; Petals lean forwards by 0 to 35 deg
- Calls: `echoes_kernel::measure` `echoes_kernel::pattern::copies` `echoes_kernel::pattern::onto_frames` `echoes_kernel::pattern::onto_points` `echoes_kernel::pattern::varied` `echoes_kernel::solid::extrude`

**[Frame of a bee hive](src/patterns/pattern_places/bee_frame.rs)** (`pattern_places_bee_frame`). A wooden frame full of comb. One wax cell is drawn and copied to the points of a hexagonal grid inside the opening, as close as round things can lie. Filled cells make two patches of honey. A few bees sit at random places inside the frame, each turned further than the one before.

- Shows: hexagonal grid inside an outline; at random inside an outline; angle changes from copy to copy
- Settings: Width of a cell 10 to 18 mm; Width of the opening 170 to 260 mm; Bees 2 to 10; Number that seeds the dice 1 to 30
- Calls: `echoes_kernel::measure` `echoes_kernel::pattern::copies` `echoes_kernel::pattern::hexagonal` `echoes_kernel::pattern::onto_points` `echoes_kernel::pattern::random` `echoes_kernel::pattern::varied`

**[Tray of cupcakes](src/patterns/pattern_places/cupcakes.rs)** (`pattern_places_cupcakes`). A baking tray whose cups lie on a square grid inside its rim. One cake is drawn and copied to every cup. One sugar pearl is drawn too: a ring of pearls around the cake, and that whole ring again on every cake, is a pattern of a pattern. Sugar sticks lie at random places between the cups.

- Shows: square grid inside an outline; pattern of a pattern; at random inside an outline; angle changes from copy to copy
- Settings: Cups in a row 3 to 5; Rows 2 to 3; Pearls around each cake 4 to 12; Sugar sticks on the tray 10 to 40
- Calls: `echoes_kernel::cut` `echoes_kernel::pattern::circle as ring` `echoes_kernel::pattern::combined` `echoes_kernel::pattern::copies` `echoes_kernel::pattern::onto_points` `echoes_kernel::pattern::random` `echoes_kernel::pattern::square` `echoes_kernel::pattern::varied` `echoes_kernel::solid::cone` `echoes_kernel::solid::extrude` `echoes_kernel::solid::sphere`

## Curves and surfaces themselves

### Plane and middle line of given things (`best_plane`)

Reads a plane or a line out of what is there: the plane that lies best between many measured points and the largest distance left, the plane in which some edges lie, and the middle line of a body that looks like a pipe, as lines and arcs.

- Built: plane that lies best between many points; the plane in which some edges lie; middle line of a body that looks like a pipe

**[Machine foot with probed pads](src/curves/best_plane/bearing_foot.rs)** (`best_plane_bearing_foot`). The four pads of a cast foot are rough and stand crooked. Their tops were probed at 64 points, and the plane that lies best between them tells how much to mill away and what wedge shim brings the bearing level again.

- Shows: plane that lies best between many points; the plane in which some edges lie
- Settings: Tilt of the cast pads 1 to 5 deg; Direction of the tilt 0 to 90 deg; Pads higher and lower by 0.5 to 1.5 mm; Milled below the lowest point 0.5 to 1.5 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::helpers::best_plane` `echoes_kernel::helpers::plane_beside` `echoes_kernel::helpers::plane_of_edges` `echoes_kernel::hole::hole` `echoes_kernel::join` `echoes_kernel::moved` `echoes_kernel::solid::half_space` `echoes_kernel::topology`

**[Exhaust pipe, read back](src/curves/best_plane/exhaust.rs)** (`best_plane_exhaust`). A bent pipe comes as a finished solid, as from a file without history. Its middle line is found as straight pieces and arcs, which give the bending table. Flanges are set across its ends and a heat wrap is run along the line, over both bends.

- Shows: middle line of a body that looks like a pipe
- Settings: First bend 30 to 90 deg; Second bend 30 to 90 deg; Second bend turned around the pipe by 0 to 180 deg; Radius of the bends 28 to 50 mm
- Calls: `echoes_kernel::helpers::centre_of_curve` `echoes_kernel::helpers::middle_line` `echoes_kernel::helpers::plane_across` `echoes_kernel::hole::hole` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::pipe` `echoes_kernel::topology` `echoes_kernel::turn`

**[Feed hopper with a hinged lid](src/curves/best_plane/hopper.rs)** (`best_plane_hopper`). A hopper with flaring walls whose mouth was sawn off at a slant. The plane in which the eight edges of its rim lie is found, and on it the seal and the lid are built. The lid turns on a hinge along the lowest edge.

- Shows: plane that lies best between many points; the plane in which some edges lie
- Settings: Slant of the mouth 5 to 30 deg; Direction of the slant 0 to 80 deg; Thickness of the wall 2 to 4 mm; Lid opened by 0 to 100 deg
- Calls: `echoes_kernel::cut` `echoes_kernel::face::shell` `echoes_kernel::helpers::axis_through` `echoes_kernel::helpers::plane_beside` `echoes_kernel::helpers::plane_of_edges` `echoes_kernel::hole::hole` `echoes_kernel::join` `echoes_kernel::moved` `echoes_kernel::solid::extrude` `echoes_kernel::solid::half_space` `echoes_kernel::topology` `echoes_kernel::turn`

### Work on NURBS curves and surfaces (`nurbs_edit`)

Works on the points that pull a curve or a surface: adds knots or a higher degree without changing the shape, cuts, turns around, joins and splits into Bezier pieces, or takes knots out within a tolerance.

- Built: points, derivatives, cut, reversed, with more knots, with a higher degree; circles, ellipses, extruded and revolved surfaces as NURBS; take knots out, lower the degree, within a tolerance; several curves into one; into Bezier pieces and back; periodic curves and surfaces as such

**[Car bonnet and its control net](src/curves/nurbs_edit/bonnet.rs)** (`nurbs_edit_bonnet`). A bonnet is one smooth surface, shaped by a net of control points. A designer who wants to change a small spot first needs more points there: adding knots or raising the degree gives a finer net and leaves every point of the surface where it was. The nose is cut off where the front panel begins, and the surface falls into the Bezier patches between its knots, shown as panels.

- Shows: points, derivatives, cut, reversed, with more knots, with a higher degree; into Bezier pieces and back
- Settings: Knots added each way 0 to 3; Degree 3 to 4; Part cut off at the nose 0 to 0.2
- Calls: 

**[Vase in Bezier pieces](src/curves/nurbs_edit/vase.rs)** (`nurbs_edit_vase`). The outline of a vase is one smooth spline. It splits into Bezier pieces, each with only four control points, and each piece turned around the axis is a ring of the vase. Joined again, the pieces give back the very curve they came from.

- Shows: into Bezier pieces and back; circles, ellipses, extruded and revolved surfaces as NURBS
- Settings: Gap between the rings 0 to 16 mm; Opening cut into the vase 30 to 180 deg; Radius of the belly 30 to 46 mm; Wall 1.5 to 4 mm
- Calls: `echoes_kernel::moved` `echoes_kernel::surface::thicken`

**[Camshaft](src/curves/nurbs_edit/camshaft.rs)** (`nurbs_edit_camshaft`). Three cams turn on one shaft, each a third of a turn after the one before. The outline of a cam is an arc, two straight flanks and an elliptical nose. Written as NURBS and joined, they are one curve, which the cam is pushed up from in a single smooth face.

- Shows: several curves into one; circles, ellipses, extruded and revolved surfaces as NURBS; points, derivatives, cut, reversed, with more knots, with a higher degree
- Settings: Radius of the back of the cam 14 to 22 mm; Length of the straight flanks 3 to 16 mm; Length of the nose 12 to 36 mm; Width of a cam 9 to 20 mm
- Calls: 

**[Ribs of a model wing](src/curves/nurbs_edit/wing.rs)** (`nurbs_edit_wing`). A wing section often comes from another program as a spline of degree 5 with many knots. Before the ribs are cut, the degree goes down to 3 and needless knots are taken out, never moving the curve by more than the tolerance. The same lean curve, cut at the nose and pushed along the span, is the skin over the front.

- Shows: take knots out, lower the degree, within a tolerance; circles, ellipses, extruded and revolved surfaces as NURBS; points, derivatives, cut, reversed, with more knots, with a higher degree
- Settings: Tolerance 0.02 to 0.5 mm; Chord of the wing 140 to 220 mm; Ribs 3 to 7; Thickness as a share of the chord 0.1 to 0.18
- Calls: `echoes_kernel::surface::thicken`

**[Steering wheel with a seamless rim](src/curves/nurbs_edit/steering_wheel.rs)** (`nurbs_edit_steering_wheel`). The whole rim is one spline surface that knows that it goes around, both around the wheel and around the tube. Its finger waves, its flat bottom and the two thumb rests are only moved points; one thumb rest lies right where the surface begins, and still no crease appears there. The hub cover is a closed curve of the same kind.

- Shows: periodic curves and surfaces as such
- Settings: How far the thumb rests stand out 0 to 10 mm; Depth of the finger waves 0 to 3.2 mm; Finger waves around the rim 10 to 14; How much the bottom is flattened 0 to 34 mm
- Calls: `echoes_kernel::solid::sphere`

### Simpler curve near a curve (`approximate`)

Lays a smooth curve near many points, or makes a curve or surface with fewer control points, never farther from the given one than a tolerance.

- Built: curve near many points, within a tolerance; curve or surface with fewer points, within a tolerance; smoothest curve with given ends

**[Guitar body from traced points](src/curves/approximate/guitar.rs)** (`approximate_guitar`). The outline of an old guitar is traced as many single points, each a little off. A smooth curve is laid near them that misses none by more than the tolerance, and the new body is cut along it. A small tolerance follows every slip of the hand, a larger one gives fewer control points and a calm edge.

- Shows: curve near many points, within a tolerance
- Settings: Tolerance 2 to 6 mm; Traced points 32 to 60; Scatter of the points 0 to 3.5 mm
- Calls: `echoes_kernel::examine`

**[Bus shelter with a corrugated roof](src/curves/approximate/shelter.rs)** (`approximate_shelter`). Each wave of the old roof was surveyed as a surface through 25 points. A surface with far fewer control points is made that stays within the tolerance everywhere, and the sheet of the new roof is cut to its shape.

- Shows: curve or surface with fewer points, within a tolerance
- Settings: Tolerance 0.05 to 1 mm; Waves 4 to 7; Height of the waves 3 to 6 mm
- Calls: `echoes_kernel::examine` `echoes_kernel::moved`

**[Trail map from recorded positions](src/curves/approximate/trail.rs)** (`approximate_trail`). A receiver recorded positions along a walking trail, and the curve through all of them has a control point for each. A curve with far fewer points is made that stays within the tolerance. The clear tube around it has the tolerance as radius, so every recorded position lies inside.

- Shows: curve or surface with fewer points, within a tolerance
- Settings: Tolerance 2 to 4 mm; Recorded positions 30 to 42
- Calls: `echoes_kernel::examine` `echoes_kernel::solid::cone` `echoes_kernel::solid::pipe`

**[Insect tent for the table](src/curves/approximate/tent.rs)** (`approximate_tent`). A little tent that keeps insects off the food on a table. Each pole is a thin rod of a fixed length, bent between two feet: it takes the shape with the least bend, the elastica that Euler found. Two such hoops lean together, a bow of even bend joins their tops, and the round frame of the opening stands in the front.

- Shows: smoothest curve with given ends
- Settings: Length of each pole 450 to 570 mm; Distance between the feet of a pole 325 to 400 mm; How far the hoops lean together 6 to 20 deg
- Calls: `echoes_kernel::curve::fairest` `echoes_kernel::cut`

### Recognise simple shapes (`recognise`)

Tells whether two descriptions mean one and the same surface: another starting point, the other direction or the other side of a cone's tip make no difference, a shift, a tilt or another size of more than 0.000001 mm does. And finds the line, circle, ellipse, plane, cylinder, cone, ball or ring that a spline is.

- Built: two descriptions of one surface; a NURBS curve that is a line, circle or ellipse; a NURBS surface that is a plane, cylinder, cone, ball or ring

**[Pipe run on supports](src/curves/recognise/pipeline.rs)** (`recognise_pipeline`). Six pieces of a pipe run come with six descriptions of their walls: each with its own point on the axis, some pointing forwards and some backwards. Pieces whose walls are one cylinder get one colour. One piece sits a little high, one is tilted and one is wider, so each of these is a cylinder of its own.

- Shows: two descriptions of one surface
- Settings: Piece 4 raised by 0 to 6 mm; Piece 2 tilted by 0 to 6 deg; Piece 5 wider by 0 to 3 mm
- Calls: 

**[Gearbox housing and its machined faces](src/curves/recognise/milling.rs)** (`recognise_milling`). The lower half of a cast gearbox housing has ten faces to be machined: four feet, two pads inside and four bolt bosses on the rim. Each comes with its own description of its plane, with its own starting point, some facing down instead of up. Faces in one plane get one colour and one cutter. A face that is a little high or tilted is a plane of its own.

- Shows: two descriptions of one surface
- Settings: One bolt boss too high by 0 to 4 mm; One pad tilted by 0 to 10 deg
- Calls: `echoes_kernel::cut` `echoes_kernel::join`

**[Tool tapers in their spindles](src/curves/recognise/tapers.rs)** (`recognise_tapers`). A tool sits well only if the cone of its taper is the cone of the bore. The bore is described from the face of the spindle downwards, the taper from its small end upwards, past the other side of the tip. The same surface is found all the same; a taper with another angle or not pushed home is another one.

- Shows: two descriptions of one surface
- Settings: Angle error of the middle taper 0 to 4 deg; Right taper pulled out by 0 to 14 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::solid::cone`

**[Gasket from a spline file](src/curves/recognise/gasket_file.rs)** (`recognise_gasket_file`). A cutting machine needs lines and circles, but the file of this gasket holds splines only. Each curve is compared with a line, a circle and an ellipse. The answer comes with a proven distance, and a curve that is none of them stays a spline.

- Shows: a NURBS curve that is a line, circle or ellipse
- Settings: Distance allowed in mm 0.05 to 1; Height of the drawn belly 5 to 12 mm; Half the width of the oval ports 11 to 17 mm
- Calls: `echoes_kernel::convert::recognise`

**[Worn ball stud](src/curves/recognise/ball_stud.rs)** (`recognise_ball_stud`). The ball stud of a steering rod was measured and comes back as spline surfaces. Asked for its simple shape, each wall answers with a plane, a cylinder, a cone, a ball or a ring and its sizes, or says that it is none of them. A ball worn flat by a few hundredths is no ball any more.

- Shows: a NURBS surface that is a plane, cylinder, cone, ball or ring
- Settings: Wear at the top in mm 0 to 1.5; Distance allowed in mm 0.05 to 1; Radius of the ball 14 to 20 mm; Walls apart by 5 to 14 mm
- Calls: `echoes_kernel::convert::recognise` `echoes_kernel::file::exact` `echoes_kernel::moved` `echoes_kernel::solid::revolve`

### Nearest points (`nearest`)

Finds the places where two things come closest to each other: points, curves and surfaces in any pairing. The places are exact, and the line between them says how much room is left.

- Built: point and curve, point and surface; two curves, curve and surface, two surfaces: all places, exactly

**[Painting robot over a car body](src/curves/nearest/painting_robot.rs)** (`nearest_painting_robot`). A spray nozzle hangs over a car. To paint evenly it has to point straight at the paint, so the control asks for the nearest place on the curved body and holds the nozzle along the line to it. A second line goes to the nearest place on the sealing seam along the side.

- Shows: point and curve, point and surface
- Settings: Nozzle along the car -80 to 100 mm; Nozzle across the car -100 to 20 mm; Height of the nozzle 145 to 195 mm
- Calls: `echoes_kernel::curve::curve_tools::near` `echoes_kernel::solid::cone` `echoes_kernel::solid::sphere` `echoes_kernel::solid::torus`

**[Spacers between pipes that pass each other](src/curves/nearest/pipe_spacers.rs)** (`nearest_pipe_spacers`). Three pipes pass each other without meeting. To keep them from shaking, a spacer with two clamps goes where two of them come closest. There the spacer is shortest, and it stands square on both pipes.

- Shows: two curves, curve and surface, two surfaces: all places, exactly
- Settings: Angle of the upper pipe 65 to 115 deg; Height of the upper pipe 110 to 160 mm; Place of the bent pipe 55 to 100 mm
- Calls: `echoes_kernel::curve::curve_tools::near` `echoes_kernel::solid::pipe`

**[Room between tanks, chimney and wire](src/curves/nearest/tank_yard.rs)** (`nearest_tank_yard`). Two ball tanks for gas stand beside a chimney that is held by two wires. Before building, one asks where each pair comes closest and whether a person still fits through: ball to ball, ball to chimney and wire to ball.

- Shows: two curves, curve and surface, two surfaces: all places, exactly
- Settings: Small tank along the yard 55 to 85 mm; Radius of the small tank 35 to 48 mm; Chimney from the front 75 to 110 mm
- Calls: `echoes_kernel::curve::curve_tools::near` `echoes_kernel::solid::sphere` `echoes_kernel::solid::torus`

### Where curves and surfaces cross (`curve_crossing`)

Finds where curves cross each other or go through a surface, and the lines in which two surfaces cut. Places where they only touch are found too and told apart.

- Built: two curves; curve and surface; two surfaces, also where they only touch

**[Lantern of wire rings](src/curves/curve_crossing/wire_lantern.rs)** (`curve_crossing_wire_lantern`). Rings of wire, all of the same size and tilted in different directions, make a ball around a lamp. Two such rings always cross in two places. There the rivets go, and nobody has to say where: the crossing is found.

- Shows: two curves
- Settings: Rings 3 to 8; Tilt of the rings 35 to 70 deg; Radius of the ball 70 to 95 mm
- Calls: `echoes_kernel::curve::crossing::curve_and_curve` `echoes_kernel::solid::sphere` `echoes_kernel::solid::torus`

**[Fountain in a sloping basin](src/curves/curve_crossing/fountain.rs)** (`curve_crossing_fountain`). Jets leave a nozzle on a column and fall in parabolas. Where each one lands is where its curve first goes through a surface: the flat water or the cone of the basin wall. A splash ring is put there, lying on that surface.

- Shows: curve and surface
- Settings: Strength of the long jets 60 to 106 mm; Height of the water 8 to 30 mm; Jets of each kind 5 to 9
- Calls: `echoes_kernel::curve::crossing::curve_and_surface` `echoes_kernel::solid::revolve` `echoes_kernel::solid::torus`

**[Drum on rollers, ready for welding](src/curves/curve_crossing/drum_on_rollers.rs)** (`curve_crossing_drum_on_rollers`). A drum lies on four rollers. Two branch pipes are to be welded on: the seam of each is the line where the two cylinders cross. The rollers only touch the drum, each along a straight line, and the ball of a dial gauge touches it in one point. Rollers and ball are clear, so that one sees those places.

- Shows: two surfaces, also where they only touch
- Settings: Lean of the tall pipe 0 to 35 deg; Radius of the tall pipe 18 to 34 mm; Half the width between the rollers 50 to 72 mm
- Calls: `echoes_kernel::curve::crossing::surfaces` `echoes_kernel::solid::sphere`

### Bend, length and direction of curves and surfaces (`curve_properties`)

Tells for any place on a curve or a surface where it is, which way it runs and how much it bends. It measures lengths along curves and finds the sharpest and the flattest places.

- Built: point, direction, normal, length; bend of a curve and of a surface (curvature, both main directions); place at a length along a curve, evenly spaced places; where a curve bends most and least, and its turning points

**[Roller coaster](src/curves/curve_properties/roller_coaster.rs)** (`curve_properties_roller_coaster`). A closed track that climbs and dives. The ties lie at equal steps along it, however steep or curved it is, and each car of the train stands a given length behind the one before. The direction of the track turns every tie and car the right way.

- Shows: point, direction, normal, length; place at a length along a curve, evenly spaced places
- Settings: How far round the train is 0 to 1; Spacing of the ties 14 to 30 mm; Cars 1 to 6
- Calls: `echoes_kernel::join`

**[Cam with its comb of bends](src/curves/curve_properties/cam_comb.rs)** (`curve_properties_cam_comb`). A cam lifts a flat tappet: a round base circle, two straight flanks and a narrow round nose. Teeth stand square on the outline at equal steps of its length, each as long as the outline bends there: the sharper the bend, the longer the tooth.

- Shows: point, direction, normal, length; bend of a curve and of a surface (curvature, both main directions)
- Settings: Turn of the camshaft 0 to 360 deg; Lift of the nose 15 to 30 mm; Radius of the nose 7 to 15 mm; Teeth of the comb 40 to 120
- Calls: 

**[Winding country road with marker posts](src/curves/curve_properties/mountain_road.rs)** (`curve_properties_mountain_road`). A road planner wants warning posts where the road bends hardest, passing places where it is straightest and a sign where a left bend turns into a right one. All these places are found on the middle line of the road, and the sharpest bend gets the circle that fits it.

- Shows: where a curve bends most and least, and its turning points; place at a length along a curve, evenly spaced places
- Settings: How far the hairpin reaches 85 to 115 mm; How far the lower bend swings 45 to 90 mm
- Calls: `echoes_kernel::solid::cone`

**[Shell roof with its directions of bend](src/curves/curve_properties/shell_roof.rs)** (`curve_properties_shell_roof`). A curved roof for a bus stop. Builders lay the reinforcing bars along the two directions in which the shell bends most and least. At each place of a grid both are found: orange where the roof curves upwards in that direction, blue where it curves downwards.

- Shows: bend of a curve and of a surface (curvature, both main directions); point, direction, normal, length
- Settings: Rise along the roof 20 to 55 mm; Rise across the roof -45 to 30 mm; Crosses along the roof 4 to 8
- Calls: 

### Lines and circles that touch others (`tangent_figures`)

Finds straight lines and circles that touch given curves exactly: every answer, not just one. It can also draw the curve on which the centres of all such circles lie.

- Built: lines touching two curves; circles touching two or three curves, with a radius or a centre on a curve; all answers; curves on which the centres of all touching circles lie

**[Engine belt drive with tensioner](src/curves/tangent_figures/belt_drive.rs)** (`tangent_figures_belt_drive`). One flat belt drives the alternator and the water pump from the crankshaft. A tensioner presses on the back of the belt. Every straight run is a line that touches two pulleys: four such lines exist, and the belt takes the one that leaves each pulley on the right side.

- Shows: lines touching two curves
- Settings: How far the tensioner presses in 2 to 28 mm; Radius of the alternator pulley 18 to 34 mm; Radius of the water pump pulley 24 to 42 mm; Show all four lines of one pair on or off
- Calls: `echoes_kernel::sketch::shapes::touch::lines`

**[Ball bearing with its inner ring off centre](src/curves/tangent_figures/eccentric_bearing.rs)** (`tangent_figures_eccentric_bearing`). Every ball touches the outer ring, the inner ring and the ball before it: a circle that touches three circles. Because the inner ring sits off centre, every ball has another size. The size of the inner ring is chosen so that the last ball touches the first one again.

- Shows: circles touching two or three curves, with a radius or a centre on a curve; all answers; curves on which the centres of all touching circles lie
- Settings: Balls 5 to 9; How far the inner ring is off centre 0 to 14 mm; Turn of the chain 0 to 360 deg
- Calls: `echoes_kernel::sketch::shapes::touch::centres` `echoes_kernel::sketch::shapes::touch::circles` `echoes_kernel::solid::sphere`

**[Record player with idler wheel drive](src/curves/tangent_figures/turntable_drive.rs)** (`tangent_figures_turntable_drive`). A rubber wheel carries the turning of a stepped motor shaft to the inside of the platter rim. It has to touch both, whatever step it sits on: a circle with a given radius that touches two circles. The step sets the speed of the record.

- Shows: circles touching two or three curves, with a radius or a centre on a curve; all answers; curves on which the centres of all touching circles lie
- Settings: Turns in a minute (33 1/3, 45, 78); Radius of the rubber wheel 20 to 34 mm; Motor from the middle 58 to 70 mm
- Calls: `echoes_kernel::join` `echoes_kernel::sketch::shapes::touch::centres` `echoes_kernel::sketch::shapes::touch::circles` `echoes_kernel::solid::sphere`

### Where curves and surfaces meet (`crossing`)

Finds every point where two curves meet, or where a curve goes through a surface, and says whether they cross there or only touch.

- Built: all points where two curves, or a curve and a surface meet

**[Shade sail with ropes through it](src/curves/crossing/shade_sail.rs)** (`crossing_shade_sail`). A model of a sail that gives shade, stretched between two high and two low corners. A tall mast stands in the middle, and ropes run from its top through the cloth down to pegs in the ground. Nobody can say from a drawing where a slanted rope meets a bent cloth: the operation finds each place, and there the cloth gets its hole and a brass eye that lies flat on it.

- Shows: all points where two curves, or a curve and a surface meet
- Settings: Ropes 3 to 12; High and low corners, from the middle 0 to 50 mm; Pegs, from the mast 95 to 150 mm; Height of the mast 170 to 230 mm
- Calls: `echoes_kernel::curve::crossing::curve_and_surface` `echoes_kernel::cut` `echoes_kernel::solid::torus` `echoes_kernel::surface::stitch_pieces` `echoes_kernel::surface::thicken`

**[Window grille with a rosette](src/curves/crossing/rosette.rs)** (`crossing_rosette`). A grille of flat steel bars for a window: a square, a large ring in it, and a rosette of smaller rings that touch the large one. Each bar is drawn as a line or a circle. The operation takes them two by two, finds all places where they meet, and tells the crossings from the places where two only touch. A brass rivet goes on every crossing, a copper one on every touch.

- Shows: all points where two curves, or a curve and a surface meet
- Settings: Rings in the rosette 5 to 12; Radius of these rings 34 to 52 mm; Width of the bars 2 to 5 mm; Rivets on or off
- Calls: `echoes_kernel::curve::crossing::curve_and_curve` `echoes_kernel::join` `echoes_kernel::solid::cone`

**[Light rays through a lens](src/curves/crossing/lens.rs)** (`crossing_lens`). A lamp sends parallel rays through a glass lens onto a screen. The operation finds where a ray meets the front of the glass. There the ray bends by the law of refraction and is a new line, which is followed to the back of the glass and from there to the screen. So the three pieces of each ray come from three crossings of a line and a surface.

- Shows: all points where two curves, or a curve and a surface meet
- Settings: Radius of both glass surfaces 65 to 140 mm; How strongly the glass bends light 1.3 to 1.7; Outermost ray, from the middle 10 to 34 mm; Rays on each side of the middle 1 to 6; Screen, from the middle of the lens 60 to 180 mm
- Calls: `echoes_kernel::curve::crossing::curve_and_curve` `echoes_kernel::curve::crossing::curve_and_surface` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::solid::revolve`

### Curve beside a curve (`curve_offset`)

Makes a curve that runs beside another one at the same distance everywhere, in a plane or in space. Two of them are the rails of a track, the tubes of a sign or the handrail of a stair.

- Built: beside a curve, in a plane and in space

**[Model railway](src/curves/curve_offset/model_railway.rs)** (`curve_offset_model_railway`). Only the middle of the track is drawn: a straight piece and three arcs that run into each other. The edges of the ballast bed, the two rails and the platform are curves beside it, each at its own distance, so they stay parallel through every bend, also where it turns the other way.

- Shows: beside a curve, in a plane and in space
- Settings: Gauge of the track 16 to 24 mm; Width of the ballast bed 36 to 48 mm; How far round the engine is 0 to 1; How high the middle of the far side arches 90 to 140 mm
- Calls: `echoes_kernel::join` `echoes_kernel::solid::cone`

**[Spiral stair](src/curves/curve_offset/spiral_stair.rs)** (`curve_offset_spiral_stair`). The line on which one walks is a helix. The inner and the outer beam of the stair are curves beside it in space: half the width to each side, at the same height everywhere. The handrail is the outer one, lifted.

- Shows: beside a curve, in a plane and in space
- Settings: Width of the stair 44 to 76 mm; Height of one turn 120 to 190 mm; Turns 0.75 to 1.75
- Calls: 

**[Neon sign with a heart](src/curves/curve_offset/neon_sign.rs)** (`curve_offset_neon_sign`). A sign with a heart of light over two waves. Only one line is drawn for each half of the heart and one for the wave. Every further tube is the curve beside it, so the tubes keep the same distance through every bend.

- Shows: beside a curve, in a plane and in space
- Settings: From tube to tube 10 to 15 mm; Width of the heart 0.9 to 1.2; Thickness of the tubes 4 to 7 mm
- Calls: 

### Curve made longer (`curve_extend`)

Makes a curve longer behind its end: straight ahead, on a circle, as it bends itself, or up to a given point. The old part stays exactly where it was.

- Built: straight, round, as it bends, up to a point

**[Coat rack with four hooks](src/curves/curve_extend/coat_rack.rs)** (`curve_extend_coat_rack`). Four wire hooks on a wooden board. All begin as the same short bent wire. The red part is what the operation added: the first goes on straight, the second on a circle, the third as the wire itself bends, and the fourth up to a pin on the board.

- Shows: straight, round, as it bends, up to a point
- Settings: Length of the added pieces 10 to 48 mm; How far the start wire dips 16 to 28 mm; Height of the pin for the fourth hook 30 to 46 mm; What the fourth hook keeps at the joint (direction and bend, direction only, also how the bend changes)
- Calls: `echoes_kernel::join` `echoes_kernel::solid::pipe` `echoes_kernel::solid::sphere`

**[Iron garden gate with scrolls](src/curves/curve_extend/iron_gate.rs)** (`curve_extend_iron_gate`). A gate with an arched top, forged from round iron. Every bar is first only a short stub on the bottom rail, and every scroll only a short bend. The operation leads each bar straight up until it meets the arch, and curls each bend further into a scroll. The red iron is what it added.

- Shows: straight, round, as it bends, up to a point
- Settings: How the scrolls go on (on a circle, as they bend); Length of each curl 20 to 62 mm; Height of the arch in the middle 195 to 240 mm; Bars on each side 2 to 4
- Calls: `echoes_kernel::solid::pipe` `echoes_kernel::solid::sphere` `echoes_kernel::solid::torus`

**[Ramp up to a road bridge](src/curves/curve_extend/road_ramp.rs)** (`curve_extend_road_ramp`). A road on pillars, and a ramp that climbs up to it from the ground. The drawn centre line of the ramp ends short of the bridge. The operation adds the missing piece up to the point where the joining lane begins, so that it starts exactly as the drawn ramp ends and arrives along the road.

- Shows: straight, round, as it bends, up to a point
- Settings: Height of the bridge deck 30 to 55 mm; Where the drawn ramp stops, along the road -70 to -20 mm; What the added piece keeps (direction and bend, direction only)
- Calls: `echoes_kernel::solid::sweep_by`

### Curve cut, turned around, begun elsewhere (`curve_cut`)

Takes a curve apart without changing its shape: it cuts it at places or takes a range of it, turns it around, or lets a closed curve begin at another place.

- Built: at places along it, a range, turned around, begun elsewhere

**[Model racing circuit](src/curves/curve_cut/racing_circuit.rs)** (`curve_cut_racing_circuit`). The track is drawn as one closed line. The operation lets that line begin where the start gate is to stand, divides it into sectors of the same length, cuts out the bend that gets red and white kerbs, and turns the line around for a race the other way.

- Shows: at places along it, a range, turned around, begun elsewhere
- Settings: Start line, as a share of the lap from where the line was drawn 0 to 0.95; Number of sectors 2 to 5; Drive the other way round on or off
- Calls: `echoes_kernel::measure` `echoes_kernel::solid::sweep_by`

**[Roller coaster built in pieces](src/curves/curve_cut/coaster.rs)** (`curve_cut_coaster`). The whole track is one closed line with hills. To build it, the operation cuts the line into pieces of one length, so that all rails can be ordered alike and packed flat. A gap between the pieces shows each cut.

- Shows: at places along it, a range, turned around, begun elsewhere
- Settings: Number of rail pieces 8 to 20; Gap between two pieces 1.5 to 15 mm; Lift every second piece 0 to 30 mm; Where the first piece begins, as a share of the track 0 to 0.95
- Calls: `echoes_kernel::solid::sweep_by`

**[Zip, half closed](src/curves/curve_cut/zip.rs)** (`curve_cut_zip`). Below the slider the two sides of a zip lie on one line; above it each side follows its own curve. The operation cuts that middle line off at the slider, and finds places at even lengths on all curves, where the teeth sit. The two sides are half a step apart, so that their teeth mesh.

- Shows: at places along it, a range, turned around, begun elsewhere
- Settings: How far the zip is closed 0.2 to 0.7; How wide the open end stands apart, on each side 20 to 60 mm; From one tooth to the next on one side 8 to 14 mm
- Calls: `echoes_kernel::solid::sweep_by`

### Spline surface cut, refined, extended, shifted (`surface_edit`)

Changes a spline surface: cuts a range out of it or splits it, gives it a finer net of points without moving it, turns its two directions, makes it longer at a border, or makes a second surface at a fixed distance.

- Built: cut to a range, split; raise the degree; insert knots; swap or reverse the directions; extend; offset, exact; offset, fitted within a distance

**[Sailing dinghy with a sail sewn from cloths](src/curves/surface_edit/dinghy.rs)** (`surface_edit_dinghy`). A small boat with a mainsail that is made as sails are sewn: from cloths, with thin wooden battens in the seams. The sail is designed as one smooth surface. The operation cuts out each cloth and batten, so that their edges fit exactly. The near half of the hull is the far half mirrored, then turned round in one direction, so that its front looks outwards again.

- Shows: cut to a range, split; swap or reverse the directions
- Settings: Cloths from foot to head 3 to 7; Upright seam, share from the mast 0.25 to 0.75; Fullness of the sail 8 to 34 mm; Gap between the pieces of sail 0 to 9 mm
- Calls: `echoes_kernel::moved`

**[Car bonnet with inner skin and wheel arch linings](src/curves/surface_edit/bonnet.rs)** (`surface_edit_bonnet`). The front end of a small car. The bonnet was drawn too short: the operation makes it longer until it reaches down over the nose. A real bonnet has a second, inner sheet below the outer one, a fixed distance away. Below the fenders the same is done to the round wheel arches, where the result is exact.

- Shows: extend; offset, exact; offset, fitted within a distance; cut to a range, split
- Settings: Added length of the nose 10 to 40 mm; How the nose goes on (with the same bend, straight on); Distance between the two skins 3 to 10 mm; Outer skin lifted by 0 to 50 mm
- Calls: `echoes_kernel::moved` `echoes_kernel::surface::patches::extended` `echoes_kernel::surface::patches::offset`

**[Canopy roofs with their nets of control points](src/curves/surface_edit/roofs.rs)** (`surface_edit_roofs`). Four small canopies with the same curved roof. A spline surface is steered by a net of points above it. The operation raises the degree or inserts knots: the net gets more and more points and the roof does not move at all. That is why one does it: with a finer net, pulling one point changes only a small part.

- Shows: raise the degree; insert knots; swap or reverse the directions
- Settings: New knots in each direction 1 to 4; Pull on the red point 8 to 40 mm; Directions of all four (as drawn, u and v swapped, u turned round)
- Calls: 

### Surface as a spline and as Bezier patches (`surface_convert`)

Writes a cylinder, cone, ball or ring as a spline surface with control points, without changing its shape, and takes any spline surface apart into Bezier patches and puts them together again.

- Built: Bezier patches and back; cylinder, cone, ball and ring as a spline

**[Lighthouse from round shapes and from splines](src/curves/surface_convert/lighthouse.rs)** (`surface_convert_lighthouse`). A model lighthouse: a cone for the tower, a ring for the gallery, a cylinder for the lamp and half a ball for the roof. Beside it stands the same lighthouse, but the operation has written each of these shapes as a spline surface. The shape is the same to the last digit. Now it has control points, so it can be bent, cut and joined like any free form.

- Shows: cylinder, cone, ball and ring as a spline
- Settings: Stripes of the tower 2 to 7; Height of the tower 80 to 140 mm; Gap between the floating parts 2 to 30 mm; Show the control points on or off
- Calls: `echoes_kernel::cut` `echoes_kernel::solid::cone` `echoes_kernel::solid::sphere` `echoes_kernel::solid::torus` `echoes_kernel::surface::patches::as_spline`

**[Teapot taken apart into Bezier patches](src/curves/surface_convert/teapot.rs)** (`surface_convert_teapot`). A teapot made of four smooth surfaces: belly, lid, spout and handle. Each of them is really a row of simple patches, every one steered by its own small net of points. Milling machines and drawing programs often want these patches one by one. The operation takes each surface apart into them, and puts them together again into one surface that is the same.

- Shows: Bezier patches and back
- Settings: Gap between the patches 0 to 12 mm; Radius of the belly 38 to 55 mm; Patch that is pulled out, from the foot up 1 to 4
- Calls: `echoes_kernel::surface::patches::bezier_pieces` `echoes_kernel::surface::patches::joined`

**[Wind turbine with twisted blades](src/curves/surface_convert/turbine.rs)** (`surface_convert_turbine`). A model wind turbine. Each blade is a twisted surface with a front and a back. To make such a blade, a workshop wants it as simple patches. The operation takes the upper blade apart into them; the other two are the same patches joined again. The tower, the house and the nose are round shapes written as splines.

- Shows: Bezier patches and back; cylinder, cone, ball and ring as a spline
- Settings: Pitch of the blades 0 to 35 deg; Gap between the patches 0 to 8 mm; Widest part of a blade 24 to 44 mm
- Calls: `echoes_kernel::surface::patches::as_spline` `echoes_kernel::surface::patches::bezier_pieces` `echoes_kernel::surface::patches::joined`

### Bends of a surface (`surface_measure`)

Says how a surface bends at a point: the radius of the strongest and of the weakest bend through it, and in which two directions they lie.

- Built: curvature at a point

**[Saddle stool with its bends marked](src/curves/surface_measure/saddle_stool.rs)** (`surface_measure_saddle_stool`). A stool with a seat like a saddle. The operation is asked at a grid of places how the seat bends there. Each cross lies along the two directions of the strongest and the weakest bend: red arms curve up, blue arms curve down. An arm is longer where the seat bends less.

- Shows: curvature at a point
- Settings: Rise of the front and back 12 to 40 mm; Fall of the sides 12 to 45 mm; Crosses in each row 3 to 5
- Calls: `echoes_kernel::solid::sphere` `echoes_kernel::surface::patches::bend` `echoes_kernel::surface::patches::bezier`

**[Computer mouse, its tightest bend marked](src/curves/surface_measure/mouse.rs)** (`surface_measure_mouse`). A mouse whose curved shell is laid through five cross sections. A moulded shell must nowhere bend too tightly for the hand or the mould. The operation is asked at many places how the shell bends. Crosses show the two main directions, and an orange ring with an arrow marks the tightest place that was found.

- Shows: curvature at a point
- Settings: Height of the shell above its skirt 24 to 40 mm; Half the width of the mouse 32 to 42 mm; Crosses along the shell 3 to 5
- Calls: `echoes_kernel::solid::pipe` `echoes_kernel::solid::sphere` `echoes_kernel::solid::torus` `echoes_kernel::surface::patches::bend`

**[Swim ring with its bends marked](src/curves/surface_measure/swim_ring.rs)** (`surface_measure_swim_ring`). A swim ring floats on water. The operation is asked at places all over it how it bends. Red arms run round the tube, which bends the same everywhere. The other arms run along the ring: blue where it bends the same way as the tube, yellow on the inner side, where it bends the other way, like a saddle.

- Shows: curvature at a point
- Settings: Radius of the tube 22 to 40 mm; Radius of the ring, to the middle of the tube 80 to 125 mm; Places around the ring 6 to 12
- Calls: `echoes_kernel::solid::sphere` `echoes_kernel::solid::torus` `echoes_kernel::surface::patches::bend`

## Measuring

### Volume, area, centre, inertia (`mass`)

Measures a body: its volume, the area of its faces, its centre of mass, its moments of inertia and the main axes about which it spins without wobbling. Each number can come with the largest error that it has.

- Built: volume, area, centre of flat and round bodies; the same with spline faces; moments and main axes of inertia; a warranted error for each number

**[Flywheel on its stand](src/measuring/mass/flywheel.rs)** (`mass_flywheel`). A steel flywheel stores energy: the harder it is to spin up, the more it holds. The operation measures its volume, its centre of mass and its moment of inertia about the shaft. The orange circle shows the radius at which all the mass could sit and spin the same way. It lies far out, because the heavy part is the rim.

- Shows: volume, area, centre of flat and round bodies; moments and main axes of inertia
- Settings: Depth of the heavy rim 6 to 45 mm; Width of the heavy rim 14 to 50 mm; Spokes 3 to 8
- Calls: `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::measures::inertia` `echoes_kernel::moved`

**[Tumbler toy that stands up again](src/measuring/mass/tumbler.rs)** (`mass_tumbler`). A toy figure with a round bottom, a thin plastic shell and a metal weight inside. The operation measures the volume and centre of mass of the shell and of the weight, whose upper part is a spline surface. Both centres together give the centre of mass of the toy. While it lies below the centre of the round bottom, the toy stands up again.

- Shows: volume, area, centre of flat and round bodies; the same with spline faces
- Settings: Height of the metal weight 1 to 26 mm; Metal of the weight (iron, lead, aluminium); Height of the figure 104 to 160 mm; Tilt of the right figure 10 to 60 deg
- Calls: `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::revolve`

**[Balanced crankshaft](src/measuring/mass/crankshaft.rs)** (`mass_crankshaft`). A crankshaft with two cranks runs without shaking when its centre of mass lies on the shaft and one of its main axes is the shaft itself. The operation finds both. The arrows are the three main axes at the centre of mass, and the thin black line is the shaft. The crankshaft behind has no counterweights: its long arrow leans away from the black line.

- Shows: volume, area, centre of flat and round bodies; moments and main axes of inertia
- Settings: Counterweights, in parts of what balances 0 to 1.4; Second crankpin (on the other side, on the same side); Crankpins, from the shaft 26 to 42 mm
- Calls: `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::measures::inertia`

**[Set of test weights](src/measuring/mass/test_weights.rs)** (`mass_test_weights`). Scales are checked with weights whose mass is known together with its largest error. The operation does the same for a body: volume, centre and moments come with a bound that the true value cannot leave. Here it sets the height of each weight. The best class of real weights may be 0.5 mg wrong on a kilogram; the measured mass is sure to less than a thousandth of that.

- Shows: a warranted error for each number
- Settings: Density of the metal, g/cm³ 7.8 to 8.9 mm; Depth of the hole in the foot, % of the radius 10 to 150 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::measures::warranted` `echoes_kernel::moved` `echoes_kernel::solid::revolve`

### Box around a body (`box_around`)

Finds the smallest box around a body whose sides run along the axes, or along any other three axes that are given, from the exact edges and surfaces. It also turns the box until it is as small as it can be.

- Built: along the axes, exact; along any given axes; the smallest box in any direction

**[Tilted bracket in two boxes](src/measuring/box_around/bracket.rs)** (`box_around_bracket`). A wall bracket lies at a slant, as a part often does in a drawing. The operation puts a box around it twice: along the axes of the room, and along the axes of the bracket itself. The second box is the size of the stock it is cut from, however the bracket is turned.

- Shows: along the axes, exact; along any given axes
- Settings: Tilt of the bracket -45 to 45 deg; Turn of the bracket -90 to 90 deg; Length of the arm 80 to 160 mm; Height of the upright 60 to 130 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::moved`

**[Gift box for a jewel ring](src/measuring/box_around/ring.rs)** (`box_around_ring`). A jeweller wants a gift box that is just large enough for a ring. On the left the ring stands tilted, and the orange frame is its box along the axes of the room, which has much empty space. On the right the same ring lies in the gift box, whose inside is the box along the axes of the ring itself, with a little play.

- Shows: along the axes, exact; along any given axes
- Settings: Lean of the ring on show 0 to 60 deg; Turn of the ring on show -60 to 60 deg; Radius of the ring 17 to 28 mm; Radius of the gem 7 to 13 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::moved` `echoes_kernel::solid::cone` `echoes_kernel::solid::extrude` `echoes_kernel::solid::torus`

**[Pipe fittings packed in a crate](src/measuring/box_around/crate_of_parts.rs)** (`box_around_crate_of_parts`). Seven pipe parts are to go into one crate. The operation measures the box around each of them, and the boxes are set in two rows with a gap between them, so no part touches another. The spare pipe is cut to fill the second row, and the crate is made to the size that the rows need.

- Shows: along the axes, exact
- Settings: Gap between the boxes 7 to 20 mm; Turn of the hex nut 0 to 60 deg; Radius of the hand wheel 24 to 46 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::moved` `echoes_kernel::solid::cone` `echoes_kernel::solid::pipe`

**[Lever packed in its smallest box](src/measuring/box_around/packed_lever.rs)** (`box_around_packed_lever`). A cast bell crank lies at a slant in the room. The box along x, y and z has a lot of air in it. The operation turns the box until it is as small as it can be, and that box is the packing case that is milled for the casting.

- Shows: the smallest box in any direction
- Settings: Angle between the arms 100 to 160 deg; Length of the long arm 90 to 150 mm; Length of the short arm 60 to 90 mm; Turn on the table -90 to 90 deg; Lean of the casting 0 to 40 deg
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::moved`

**[Crank throw and its smallest stock](src/measuring/box_around/crank_throw.rs)** (`box_around_crank_throw`). A forged crank throw with its pin at any angle round the shaft. The smallest box turns with the pin, so it keeps its size. The thinnest cylinder around the part is the bar it can be turned from, and the smallest ball shows how much room it needs to tumble in a blasting drum.

- Shows: the smallest box in any direction
- Settings: Angle of the pin 0 to 180 deg; Throw of the pin 24 to 50 mm; Radius of the webs 20 to 30 mm; Length of a journal 20 to 45 mm
- Calls: `echoes_kernel::join` `echoes_kernel::solid::cone`

### Smallest distance (`distance`)

Tells how near two things come to each other, and at which two places. Things are whole bodies, single faces, edges or points. Of flat faces and straight edges it also tells the angle between them, and of any two things the largest distance.

- Built: between bodies, faces, edges, points; angle between faces and edges; the largest distance between two things

**[Gear pump and the gaps in it](src/measuring/distance/gear_pump.rs)** (`distance_gear_pump`). Two gears turn in a housing and carry oil from below to above. The gaps have to be small, but nothing may touch. The operation finds the smallest distance from each gear to the round wall, and from gear to gear. Each orange ring stands around the place where the two are nearest, with a short bar across the gap.

- Shows: between bodies, faces, edges, points
- Settings: Room between teeth and wall 2.5 to 7 mm; Gears turned by 0 to 36 deg; Blue gear hangs lower by 0 to 2 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::solid::torus`

**[Drone in a cage of wire](src/measuring/distance/drone_cage.rs)** (`distance_drone_cage`). A small drone flies inside a ball of wires, so that its rotors hurt nobody. The discs are the room in which the blades turn. The operation measures from every disc, a body, to the middle line of every wire, an edge, and gives the smallest distance and its two places. The thick orange bar connects them; that rotor is yellow and that wire red. The largest distance can be asked as well: the thin blue bar goes from the far rim of one rotor to that of the opposite one.

- Shows: between bodies, faces, edges, points; the largest distance between two things
- Settings: Drone pushed to the front 0 to 14 mm; Drone turned by 0 to 90 deg; Radius of the rotors 24 to 36 mm; Upright wires 6 to 16
- Calls: `echoes_kernel::join` `echoes_kernel::measures::farthest` `echoes_kernel::moved` `echoes_kernel::solid::revolve` `echoes_kernel::solid::sphere` `echoes_kernel::solid::torus` `echoes_kernel::turn`

**[Desk lamp and its angles](src/measuring/distance/desk_lamp.rs)** (`distance_desk_lamp`). A lamp with two arms stands on a desk. The operation gives the angle between the desk and the lower arm, from two flat faces, and the angle between the arms, from one straight edge of each. It also tells how far the middle of the bulb and the rim of the shade are above the desk. Orange bows and lines show all four.

- Shows: angle between faces and edges; between bodies, faces, edges, points
- Settings: Lower arm above the desk 45 to 85 deg; Elbow opened by 60 to 110 deg; Shade turned to the side 0 to 50 deg
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::solid::cone` `echoes_kernel::solid::sphere`

### Is a point inside (`inside`)

Says of any point whether it lies inside the material of a body, outside of it or on its skin, and whether a place on a surface belongs to a face or to a hole in it.

- Built: in a body; on a face

**[Mug with double walls, tested by dots](src/measuring/inside/insulated_mug.rs)** (`inside_insulated_mug`). A mug that keeps tea hot has two walls with an empty room between them, which nobody sees from outside. A field of dots stands in the plane through its middle, on one half of it, and the operation answers for each one: yellow dots lie in the material, red ones exactly on its skin, and blue ones in the air. The closed room between the walls counts as air, although it is all around closed.

- Shows: in a body
- Settings: Distance between two dots 4 to 10 mm; Dots shifted to the side 0 to 2 mm; Thickness of each wall 4 to 9 mm; Handle on or off
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measures::exact_place` `echoes_kernel::solid::pipe` `echoes_kernel::solid::revolve` `echoes_kernel::topology`

**[Toy bear built of blocks](src/measuring/inside/brick_bear.rs)** (`inside_brick_bear`). A round toy bear stands beside the same bear built of small blocks. Space is divided into a grid, and the operation is asked for every place of the grid: is it inside the bear? If yes, a block goes there. The colours come from the same question, asked of the muzzle alone.

- Shows: in a body
- Settings: Size of a block 8 to 16 mm; A block is set when (its middle is inside, all its corners are inside); Radius of the ears 9 to 16 mm
- Calls: `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::measures::exact_place` `echoes_kernel::moved` `echoes_kernel::solid::sphere` `echoes_kernel::topology`

**[Solar panels around the roof windows](src/measuring/inside/solar_roof.rs)** (`inside_solar_roof`). A house gets as many solar panels as fit. The sunny side of its roof is one face with holes where the windows and the chimney are. The panels stand in a grid, and for places all over each panel the operation is asked: is this place on the face? A panel is laid only when all of them are. The others stay as thin outlines.

- Shows: on a face
- Settings: Width of a panel 10 to 24 mm; Height of a panel 8 to 20 mm; Roof windows 0 to 3; Slope of the roof 25 to 45 deg
- Calls: `echoes_kernel::cut` `echoes_kernel::surface` `echoes_kernel::topology`

### Shoot a ray at a body (`ray`)

Sends a straight line into a body and lists every face that it meets, in order, on the exact surfaces: how far away each place is, whether the line goes into the material there, comes out of it or only touches, and where it runs along a face. The quick form gives the first place only, with the direction of the face, so that a ray can be reflected there.

- Built: all faces that a ray meets, in order, exactly

**[Light barrier through a ball valve](src/measuring/ray/ball_valve.rs)** (`ray_ball_valve`). A valve with a bored ball, cut open along the plane of the beams. A beam along the pipe tells whether the valve is open: it comes through the bore only then. A second beam through the wall lists every face that it meets, one beam runs down the face of the flange and one passes exactly through its outer edge.

- Shows: all faces that a ray meets, in order, exactly
- Settings: Ball turned from open 0 to 90 deg; Height of the low beam 0 to 9 mm; Tilt of the beams -4 to 4 deg
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::moved` `echoes_kernel::solid::sphere` `echoes_kernel::topology` `echoes_kernel::turn`

**[Scanner bench with an engine piston](src/measuring/ray/piston_scan.rs)** (`ray_piston_scan`). A source sends a fan of rays through a piston on to a row of detectors. Each ray lists all places where it goes into the metal and comes out again; the bar behind the detector shows how long its way in the metal is. A second fan through the plain wall above the pin proves the lengths against the formula of a ring.

- Shows: all faces that a ray meets, in order, exactly
- Settings: Height of the scan 8 to 56 mm; Piston turned by 0 to 90 deg; Rays in the fan 9 to 33
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::moved` `echoes_kernel::topology` `echoes_kernel::turn`

**[Solar cooker with a parabolic dish](src/measuring/ray/solar_dish.rs)** (`ray_solar_dish`). Parallel rays of the sun meet a dish whose section is a parabola. At the first place that each ray meets, the direction of the face turns it back, and all of them arrive in one point, where the receiver hangs. One more ray through the side of the dish lists the four faces that it meets on its way.

- Shows: all faces that a ray meets, in order, exactly
- Settings: Focal length 32 to 60 mm; Rays of the sun 4 to 14; Sun off the axis 0 to 6 deg
- Calls: `echoes_kernel::cut` `echoes_kernel::solid::revolve` `echoes_kernel::solid::sphere` `echoes_kernel::topology`

### Do bodies overlap (`interference`)

Tells whether two bodies want to be in the same place, and gives the room that both of them take, as a body with its volume. Bodies that only touch share nothing. A whole list of parts can be asked at once.

- Built: common room of two solids, with its volume; clashes of a whole assembly

**[Shaft that is too thick for its bearing](src/measuring/interference/tight_bearing.rs)** (`interference_tight_bearing`). A bearing block with a brass bush, and the shaft that shall turn in it. The bush has a hole of 30 mm. The operation asks whether the shaft and the bush want to be in the same place, and gives the room that both take: a thin tube when the shaft is too thick, two crescents when it only stands askew.

- Shows: common room of two solids, with its volume
- Settings: Diameter of the shaft 27 to 34 mm; Shaft askew by 0 to 8 deg; Shaft drawn beside its place by 80 to 120 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::moved` `echoes_kernel::turn`

**[Gears that stand too close](src/measuring/interference/gears.rs)** (`interference_gears`). Two gears on a stand. Their teeth fit when the axes stand 96 mm apart. Closer than that, tooth runs into tooth. The operation gives the room that both gears take at once; it stands in red before the gears, exactly at the places where they collide.

- Shows: common room of two solids, with its volume
- Settings: Axes too close by 0 to 6 mm; Small gear turned by 0 to 20 deg; Teeth of the small gear 12 to 16; Thickness of the gears 6 to 16 mm
- Calls: `echoes_kernel::join` `echoes_kernel::moved` `echoes_kernel::turn`

**[Pipes that clash in a building](src/measuring/interference/plant_room.rs)** (`interference_plant_room`). The corner of a cellar, one to twenty: water pipes, a drain, an air duct and a steel beam under the ceiling, each drawn by somebody else. Before they are built, the operation takes them two by two and asks for their common room. Whatever is red has to be drawn anew. The whole list can also be asked at once, and then it names the pairs that come too near as well.

- Shows: common room of two solids, with its volume; clashes of a whole assembly
- Settings: Height of the drain 60 to 100 mm; Riser, from the wall 20 to 60 mm; Depth of the air duct 16 to 40 mm; Thickness of the water pipes 8 to 16 mm
- Calls: `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::measures::clashes`

### Quality of a surface (`curvature_map`)

Reads a value in every place of a body and shows it in colours: how much a face leans, how it bends, how thick the wall behind it is, what a tool can reach, and how smoothly two faces go on into each other.

- Built: draft angle, bend and smoothness of borders over a whole body; thinnest wall

**[Moulded cover, ready for its mould?](src/measuring/curvature_map/housing.rs)** (`curvature_map_housing`). Every wall of a moulded cover has to lean a little, or it scrapes along the steel when the mould opens. The angle to the pull is read all over the cover, outside for the upper half of the mould and inside for the lower one.

- Shows: draft angle, bend and smoothness of borders over a whole body
- Settings: Angle that the mould needs 1 to 4 deg; Lean of the walls 2 to 6 deg; Two posts without a lean on or off; Snap windows on or off
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::moved` `echoes_kernel::solid::cone` `echoes_kernel::solid::extrude` `echoes_kernel::topology`

**[Cast pipe elbow with a moved core](src/measuring/curvature_map/elbow.rs)** (`curvature_map_elbow`). The hollow of a cast elbow comes from a core of sand. When the hot metal lifts it, the wall gets thinner above and thicker below. The thickness is measured all over the skin, and from the thinnest places the search goes on to the very thinnest one.

- Shows: thinnest wall
- Settings: How far the core has moved up 0 to 2.5 mm; Wall as it was drawn 4 to 7 mm; Thinnest wall allowed 2.5 to 5 mm; Measured with (a ball in the wall, a ray straight back)
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::moved` `echoes_kernel::solid::torus_slice` `echoes_kernel::topology`

**[Two speakers under striped light](src/measuring/curvature_map/speakers.rs)** (`curvature_map_speakers`). Lacquer shows every border between two faces. Left the corners are plain round roundings: they go on in one direction, but the bend starts at once. Right they begin to bend slowly. The stripes are what a polished body would mirror of a room with striped walls.

- Shows: draft angle, bend and smoothness of borders over a whole body
- Settings: Radius of the corners 8 to 15 mm; Stripes in the room 16 to 48; Turn of the light 0 to 60 deg
- Calls: `echoes_kernel::cut` `echoes_kernel::moved` `echoes_kernel::topology`

**[Which cutter for the mould of a door knob?](src/measuring/curvature_map/knob_mould.rs)** (`curvature_map_knob_mould`). A ball mill cuts a hollow only where the hollow bends less than its ball, and where its shaft has room. Both are read off the mould: the bend in every place, and whether the ball reaches it from above.

- Shows: draft angle, bend and smoothness of borders over a whole body
- Settings: Diameter of the ball mill 8 to 32 mm; Radius of the hollow of the neck 6 to 14 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::moved` `echoes_kernel::solid::revolve` `echoes_kernel::solid::sphere` `echoes_kernel::topology`

### Slopes and undercuts of faces (`measure`)

Tells how far every face of a part leans, seen from one direction, and which faces hang over others. So one knows before the mould is made or the printer starts whether the part will come out.

- Built: slope of every face for a direction; undercuts for a direction

**[Cast cover, coloured by slope](src/measuring/measure/casting.rs)** (`measure_casting`). A cover for a gearbox is cast in sand. The upper half of the mould is lifted off along the arrow, and every wall has to lean a little, or it tears the sand away. The operation gives the slope of each face. Green faces lean enough, yellow ones too little, and red ones stand upright or hang over. Blue ones look down and belong to the lower half of the mould.

- Shows: slope of every face for a direction
- Settings: Slope that is wanted 0.5 to 8 deg; Slope of the housing and its ribs 1 to 10 deg; Slope of the screw posts 0 to 6 deg; Mould opens tilted by 0 to 12 deg
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::mould::slopes` `echoes_kernel::solid::extrude` `echoes_kernel::topology`

**[Phone cover that is caught in its mould](src/measuring/measure/phone_cover.rs)** (`measure_phone_cover`). A cover for a phone has a lip all around that holds the phone, and openings in its sides for the plug and the buttons. The mould opens upwards, and the operation finds every place where it would be caught: a face with another one hanging over it. The hanging faces are red, and an orange arrow stands in each gap where it is widest.

- Shows: undercuts for a direction
- Settings: Lip reaches inwards by 0 to 6 mm; Room for the phone, depth 10 to 20 mm; Openings for buttons 0 to 3; Opening for the plug on or off
- Calls: `echoes_kernel::cut` `echoes_kernel::mould::undercuts` `echoes_kernel::surface::offset` `echoes_kernel::topology`

**[Jug on the bed of a printer](src/measuring/measure/printed_jug.rs)** (`measure_printed_jug`). A printer builds a jug layer by layer. A wall that leans outwards too much has nothing below it and would sag. The operation gives the slope of every flat face, seen from below upwards: green faces carry themselves, yellow ones are just possible, red ones hang over too much. Supports stand only below the red faces. A second jug with the same colours lies beside the bed and shows its underside.

- Shows: slope of every face for a direction
- Settings: Overhang that still holds 25 to 70 deg; Jug tilted by 0 to 30 deg; Sides of the jug 6 to 14; Distance between two supports 5 to 12 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::mould::slopes` `echoes_kernel::moved` `echoes_kernel::solid::pipe` `echoes_kernel::surface::sew` `echoes_kernel::topology` `echoes_kernel::turn`

## Views and drawings

### View with hidden lines (`hidden_lines`)

Shows bodies from any direction as lines: the edges and the outlines of round faces, each cut where something comes before it, so that one knows which piece is seen and which is hidden. The lines are exact curves. A quick version works on triangles.

- Built: visible and hidden edges of a body from any direction, as exact curves; outlines of round faces (silhouettes); quick version on triangles; sections with hatching: whole, half, stepped, turned, broken out

**[Bearing block and its three views](src/views/hidden_lines/bearing.rs)** (`hidden_lines_bearing`). A pedestal bearing stands inside three boards. On each board lies what one sees when one looks at the block straight towards that board: seen edges and outlines as thick black lines, hidden ones as thin blue dashes. The operation gives these lines as exact curves, so the holes are true circles.

- Shows: visible and hidden edges of a body from any direction, as exact curves; outlines of round faces (silhouettes)
- Settings: Turn the bearing on the table 0 to 90 deg; Diameter of the bore 24 to 44 mm; Hidden lines on or off
- Calls: `echoes_kernel::cut` `echoes_kernel::drawing::hidden_lines` `echoes_kernel::join` `echoes_kernel::moved`

**[Teapot seen through a pane](src/views/hidden_lines/teapot.rs)** (`hidden_lines_teapot`). One eye looks at a teapot through a clear pane. On the pane lies the picture it sees, in perspective. The operation finds the outlines of the round faces, where the look only just touches them, and cuts them and the edges where the pot itself comes before them. The same outlines lie in orange on the pot.

- Shows: outlines of round faces (silhouettes); visible and hidden edges of a body from any direction, as exact curves
- Settings: Eye to the left or the right -70 to 10 deg; Eye above the table 5 to 50 deg; Distance of the eye 280 to 600 mm; Hidden lines on or off
- Calls: `echoes_kernel::cut` `echoes_kernel::drawing::hidden_lines` `echoes_kernel::join` `echoes_kernel::solid::pipe` `echoes_kernel::solid::revolve` `echoes_kernel::solid::sphere`

**[One-cylinder engine, exact and quick view](src/views/hidden_lines/engine.rs)** (`hidden_lines_engine`). Piston, connecting rod, crankshaft, flywheel, bearings and a finned cylinder hide each other. The left board shows their lines as exact curves. The right board shows the quick version, which works on the triangles of the parts: it is made of straight pieces, and coarse triangles give coarse rings.

- Shows: quick version on triangles; visible and hidden edges of a body from any direction, as exact curves
- Settings: Turn of the crank 0 to 360 deg; Direction of the look (from the front, from above at a slant); How far the triangles may be from the round faces 0.1 to 2 mm; Hidden lines on or off
- Calls: `echoes_kernel::drawing::hidden_lines` `echoes_kernel::drawing::quick_lines`

**[Bearing housing cut in five ways](src/views/hidden_lines/housing.rs)** (`hidden_lines_housing`). A bearing housing with a flange and five screw holes. Clear planes show where it is cut. Beside it stands what is left of it, and on the board behind that the section as a drawing shows it: cut faces are hatched, holes stay white. The view from above carries the sign of the cut with its arrows.

- Shows: sections with hatching: whole, half, stepped, turned, broken out
- Settings: Kind of cut (Whole, Half, Stepped, Turned, Broken out); Diameter of the bore 20 to 32 mm; Distance of the hatch lines 3 to 8 mm; Hidden lines in the section on or off
- Calls: `echoes_kernel::drawing::cut_sign` `echoes_kernel::drawing::hidden_lines` `echoes_kernel::drawing::section_view` `echoes_kernel::measure` `echoes_kernel::moved`

### Outline seen from a direction (`silhouette`)

Finds the lines on round and free faces where a look only just touches them, and the shadow that a solid throws onto a plane, as a flat area with its holes.

- Built: the curves on round and free faces where the look only touches them; the shadow of a body as a flat area

**[Vase and ball before a wall, lit by a lamp](src/views/silhouette/vase.rs)** (`silhouette_vase`). A lamp far in front on the left, where the orange arrow comes from, throws the shadows of a vase and a brass ball onto the wall. The operation gives both shadows as flat areas with their exact borders. It also gives the lines on the round faces where the light only just touches them: they part the lit side from the dark one.

- Shows: the curves on round and free faces where the look only touches them; the shadow of a body as a flat area
- Settings: Lamp to the left of the vase 90 to 180 mm; Lamp in front of the vase 160 to 320 mm; Vase with handles on or off
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::solid::pipe` `echoes_kernel::solid::revolve` `echoes_kernel::solid::sphere` `echoes_kernel::topology` `echoes_kernel::view::shadow`

**[Handwheel in the sun](src/views/silhouette/handwheel.rs)** (`silhouette_handwheel`). A handwheel with a rim that is round outside, a hub, spokes and a turning knob stands on the floor in the sun. The operation finds the lines on the ring and on the round spokes where the sunlight only touches them, and the shadow on the floor as a flat area, with a hole for each opening that the light falls through.

- Shows: the curves on round and free faces where the look only touches them; the shadow of a body as a flat area
- Settings: Height of the sun 38 to 65 deg; Sun from behind, towards the side 40 to 65 deg; Spokes 3 to 7
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::solid::revolve` `echoes_kernel::solid::sphere` `echoes_kernel::topology` `echoes_kernel::view::shadow`

**[Foam bed for a ball valve](src/views/silhouette/foam.rs)** (`silhouette_foam`). A valve needs a bed in a foam insert that holds it in its case. The operation looks straight down on the valve and gives its outline as a flat area. This area is cut into the foam as the pocket. The lines on the round faces show where the outline comes from: they are the widest places of the valve.

- Shows: the curves on round and free faces where the look only touches them; the shadow of a body as a flat area
- Settings: Turn of the lever 0 to 90 deg; Length of the lever 40 to 68 mm; Depth of the pocket 6 to 18 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::solid::revolve` `echoes_kernel::topology` `echoes_kernel::view::shadow`

### Section through a body (`section_view`)

Gives what a plane cuts out of each solid as flat areas with their holes. The borders are exact curves, so the areas can be measured, drawn and built upon.

- Built: flat areas with holes where a plane cuts bodies, exact curves

**[Globe valve, cut along the flow](src/views/section_view/valve.rs)** (`section_view_valve`). A valve closes a pipe with a disc that a screw presses onto a ring. All of it happens inside, so one plane is laid through the middle. For every part the section gives the areas where the plane meets its material, and each part gets its own colour there.

- Shows: flat areas with holes where a plane cuts bodies, exact curves
- Settings: How far the valve is open 0.5 to 9 mm; Cut in front of or behind the middle -4 to 4 mm; Cut faces pulled forward 0 to 60 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::solid::sphere` `echoes_kernel::solid::torus`

**[One cylinder engine, cut through](src/views/section_view/engine.rs)** (`section_view_engine`). A finned cylinder with its head, two valves, a spark plug, a piston with two rings, the crank drive and the crank case. The section lays one upright plane through all of them and gives the areas of every part for itself, also where a part lies inside another one.

- Shows: flat areas with holes where a plane cuts bodies, exact curves
- Settings: Angle of the crank 0 to 360 deg; Cut in front of or behind the middle -2.5 to 2.5 mm; Cut faces pulled forward 0 to 70 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join`

**[Layer cake with cherries, cut open](src/views/section_view/cake.rs)** (`section_view_cake`). A cake shows what it is made of only when it is cut. Layers of sponge with air bubbles, cream between them, a coat of chocolate and cherries with their stones: the section gives the cut face of each of them, with a hole wherever the plane goes through a bubble.

- Shows: flat areas with holes where a plane cuts bodies, exact curves
- Settings: Cut in front of or behind the middle -5 to 5 mm; Layers of sponge 2 to 4; Cut faces pulled forward 0 to 80 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::solid::cone` `echoes_kernel::solid::sphere` `echoes_kernel::solid::torus`

### Throw a curve onto a body (`wire_projection`)

Throws curves onto the faces of a body: along a direction, from a point or square to the faces. The answer is the curves on the faces, to draw, measure or build upon.

- Built: along a direction or from a point, onto all faces that are met; square to the faces

**[Toy car with racing stripes](src/views/wire_projection/car.rs)** (`wire_projection_car`). A painter wants two stripes over the whole car and a ring on each door. Both are drawn flat, away from the car, and thrown along a direction: the stripes straight down, the rings straight across. They land on every face that lies in the way, over nose, windows and tail.

- Shows: along a direction or from a point, onto all faces that are met
- Settings: Distance of the stripes from the middle 3 to 14 mm; Width of a stripe 3 to 10 mm; Radius of the ring on the door 6 to 12 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join`

**[Lantern that throws a star onto a ball](src/views/wire_projection/lantern.rs)** (`wire_projection_lantern`). A star in a ring is drawn on a pane before a lantern. Thrown from the lamp point, the star lands large on the ball, and the ring passes the ball and lands on the wall. The rays also meet the far side of the ball and the back of the wall: these curves are given too, and the switch shows them.

- Shows: along a direction or from a point, onto all faces that are met
- Settings: Size of the drawn star 9 to 13 mm; Distance from the pane to the wall 165 to 180 mm; Radius of the ball 36 to 42 mm; Show what the rays meet further on on or off
- Calls: `echoes_kernel::join` `echoes_kernel::solid::sphere`

**[Drinking bottle with a wavy band](src/views/wire_projection/bottle.rs)** (`wire_projection_bottle`). A wavy band and a round label shall go onto a round bottle. They are drawn around and before it and thrown square to the wall: every point moves straight towards the axis, along the line that stands upright on the surface, and stays at its height.

- Shows: square to the faces
- Settings: Waves around the bottle 3 to 8; How far the band swings up and down 2 to 14 mm; Radius of the round label 10 to 24 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::solid::cone` `echoes_kernel::solid::torus`

## Triangle meshes

### Triangles for a body (`mesh_make`)

Every body carries a closed mesh of triangles that stays within 0.002 mm of its exact surfaces. It is what one sees on the screen and what a printer is given.

- Built: within 0.002 mm, closed; with a chosen distance, angle or longest side, coarser and finer

**[Drawer knob under the magnifier](src/meshes/mesh_make/knob.rs)** (`mesh_make_knob`). A knob of a doll's house drawer, less than a millimetre high. The kernel covers it with triangles that stay within 0.002 mm; here they are made forty times as large, so that one can count them.

- Shows: within 0.002 mm, closed
- Settings: Radius of the ball of the tiny knob in mm 0.15 to 0.3; Length of the neck, enlarged 4 to 8 mm; Radius of the plate of the tiny knob in mm 0.15 to 0.3
- Calls: `echoes_kernel::join` `echoes_kernel::solid::cone` `echoes_kernel::solid::sphere`

**[Watch pinion and its triangles](src/meshes/mesh_make/pinion.rs)** (`mesh_make_pinion`). A small toothed wheel of a watch with a bore and a hub. Flat tooth flanks need only two triangles each, while round hub and bore are cut into many, so that no triangle lies farther than 0.002 mm off.

- Shows: within 0.002 mm, closed
- Settings: Teeth 11 to 18; Size of a tooth (module) in mm 0.12 to 0.3; Holes through the wheel 0 to 5
- Calls: `echoes_kernel::join`

**[Glue nozzle as a print file](src/meshes/mesh_make/nozzle.rs)** (`mesh_make_nozzle`). A tiny nozzle for a glue dispenser, to be printed in metal. A print file holds nothing but triangles: the kernel's closed mesh, checked here for holes, distance from the true shape and volume.

- Shows: within 0.002 mm, closed
- Settings: Diameter of the outlet in mm 0.1 to 0.4; Width across the flats of the hex in mm 2 to 2.6; Diameter of the neck in mm 1.3 to 1.8
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::solid::cone`

**[Handwheel in triangles, three ways](src/meshes/mesh_make/handwheel_three_ways.rs)** (`mesh_make_handwheel_three_ways`). The handwheel of a valve: a rounded rim, spokes and a bored hub. The same exact body is turned into triangles three times: within a chosen distance, with a chosen angle between neighbouring pieces, and with no side longer than chosen.

- Shows: with a chosen distance, angle or longest side, coarser and finer
- Settings: Distance from the exact surface in mm (blue) 0.15 to 1.5; Angle between neighbouring pieces in degrees (yellow) 22 to 60; Longest side (green) 7 to 12 mm; Spokes 3 to 6
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::solid::revolve` `echoes_kernel::topology` `echoes_kernel::triangles::triangles`

**[Lifting lug meshed for a strength calculation](src/meshes/mesh_make/lifting_lug_strength.rs)** (`mesh_make_lifting_lug_strength`). A lug that is welded or bolted to a load and carries it on a shackle. The stresses are highest around the eye. For their calculation the triangles have to be even, small there and growing gently away from it.

- Shows: with a chosen distance, angle or longest side, coarser and finer
- Settings: Longest side away from the eye 5 to 10 mm; Longest side around the eye 1.2 to 3.5 mm; How much longer a side may be than its neighbour 1.15 to 1.8; Diameter of the eye 18 to 30 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::topology` `echoes_kernel::triangles::triangles`

**[Lamp foot with levels of detail](src/meshes/mesh_make/lamp_foot_levels.rs)** (`mesh_make_lamp_foot_levels`). A turned foot for a table lamp with a bore for its cable. For a calculation or for further modelling it becomes four-sided pieces; for a picture it is made in three levels of detail, and the coarsest one that still looks exact from the chosen distance is taken.

- Shows: with a chosen distance, angle or longest side, coarser and finer
- Settings: Longest side of the four-sided pieces 5 to 12 mm; Distance of the finest level in mm 0.05 to 0.2; How much coarser each level is than the one before 3 to 6; Viewing distance in metres 0.5 to 20
- Calls: `echoes_kernel::solid::revolve` `echoes_kernel::topology` `echoes_kernel::triangles::level_within` `echoes_kernel::triangles::levels` `echoes_kernel::triangles::triangles`

### Join, cut, intersect meshes (`mesh_boolean`)

Joins bodies of flat facets into one, cuts one out of another, or keeps only what two of them share. The result is a closed mesh again.

- Built: flat facets; meshes from files that are not clean

**[Model railway mountain with a tunnel](src/meshes/mesh_boolean/mountain.rs)** (`mesh_boolean_mountain`). A mountain for a model railway, made of flat facets. Two peaks are joined into one mountain, a tunnel is cut through it for the track, and a jagged cloud splits it: what the two share is snow, what is left is rock.

- Shows: flat facets
- Settings: Width of the tunnel 10 to 16 mm; Height of the tunnel 14 to 21 mm; Height of the snow line 24 to 38 mm; Track to the side -9 to 3 mm
- Calls: `echoes_kernel::common` `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::scale`

**[Ring with a faceted stone](src/meshes/mesh_boolean/gem.rs)** (`mesh_boolean_gem`). The stone is the common part of two simple faceted stones that are turned against each other, so each gives every other facet. The mount is the band joined with a cup and claws, and the stone is cut out of it.

- Shows: flat facets
- Settings: Sides of the rough stones 6 to 9; Turn between the two stones 10 to 26 deg; Radius of the stone 6 to 8 mm; Claws 3 to 6
- Calls: `echoes_kernel::common` `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::surface::sew` `echoes_kernel::turn`

**[Screwdriver with a faceted grip](src/meshes/mesh_boolean/grip.rs)** (`mesh_boolean_grip`). A screwdriver with a faceted handle. Flutes and the bore are cut out of the handle, the soft rings are what the handle shares with flat discs, and the blade is what a bar shares with a wedge.

- Shows: flat facets
- Settings: Flutes along the handle 3 to 8; Depth of the flutes 1 to 3 mm; Thickness of the blade 7 to 10 mm; Width of the flat tip 1 to 3 mm
- Calls: `echoes_kernel::common` `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::turn`

**[Climbing rock with a cave](src/meshes/mesh_boolean/boulder.rs)** (`mesh_boolean_boulder`). A rock for a model, made quickly from rough lumps that simply go through each other in one file. The exact operations make one skin of it, trim its foot flat, and cut a cave through it with a tool that crosses itself.

- Shows: meshes from files that are not clean
- Settings: Lumps 6 to 11; Width of the cave 12 to 23 mm; Holds on the face 8 to 24; Where two lumps overlap (is rock, is hollow)
- Calls: `echoes_kernel::meshes::to_body::flat` `echoes_kernel::meshes::unclean::common` `echoes_kernel::meshes::unclean::cut` `echoes_kernel::meshes::unclean::join` `echoes_kernel::meshes::unclean::touches`

### Cut a mesh with a plane (`mesh_cut`)

Cuts a mesh of flat facets with a plane into two meshes. Each half is closed again by new flat faces where the plane went through. A mesh can also be cut into outlines: the lines in which one plane or a stack of them goes through it, with their lengths and areas.

- Built: into two closed meshes; as outlines

**[Globe opened to show its layers](src/meshes/mesh_cut/globe.rs)** (`mesh_cut_globe`). A teaching globe of the earth in facets. One plane cuts the crust, the mantle and the core; each of the two halves of every layer is a closed mesh, and the halves are swung open like a book.

- Shows: into two closed meshes
- Settings: Plane to the side of the middle -9 to 9 mm; Tilt of the plane -25 to 25 deg; How far the halves are swung open 25 to 70 deg
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::turn`

**[Geode sawn open](src/meshes/mesh_cut/geode.rs)** (`mesh_cut_geode`). A stone with a hollow full of crystals, as a collector saws it open. One plane cuts the rock and the lining with its crystals, and each half is a closed mesh that can be weighed or printed by itself.

- Shows: into two closed meshes
- Settings: Saw to the side of the middle -8 to 8 mm; Crystals 18 to 48; Thickness of the agate band 2 to 4.5 mm; How far the halves are swung open 40 to 75 deg
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::turn`

**[Lighthouse split for a small printer](src/meshes/mesh_cut/print.rs)** (`mesh_cut_print`). A model of a lighthouse is taller than the printer can build. A plane cuts its mesh into a lower and an upper piece; pins are joined to the lower one and holes cut into the upper one, so they fit together again.

- Shows: into two closed meshes
- Settings: Height of the cut 30 to 54 mm; Diameter of the pins 3 to 5 mm; Play between pin and hole 0 to 1 mm
- Calls: `echoes_kernel::common` `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::turn`

**[Frames of a boat, lofted from its hull](src/meshes/mesh_cut/hull.rs)** (`mesh_cut_hull`). A boat builder has the hull as a mesh and needs the frames that carry the planks. A stack of planes cuts the mesh into outlines, and each outline becomes a sketch of lines and splines that is pushed to the thickness of the plywood.

- Shows: as outlines
- Settings: Frames 5 to 11; Thickness of the frames 1.5 to 3.5 mm; Depth of the hull 18 to 30 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::meshes::outlines::curves` `echoes_kernel::meshes::outlines::regions` `echoes_kernel::meshes::outlines::slices` `echoes_kernel::moved`

**[Island as a model of stacked sheets](src/meshes/mesh_cut/island.rs)** (`mesh_cut_island`). A volcano island is given as a terrain mesh. Level planes cut it into outlines, which are the contour lines of a map, and each outline cut from a sheet of the same height gives a layer model of the island.

- Shows: as outlines
- Settings: Thickness of a sheet 3 to 6 mm; Height of the volcano 20 to 40 mm; Sheets lifted apart 0 to 6 mm
- Calls: `echoes_kernel::measure` `echoes_kernel::meshes::outlines::regions` `echoes_kernel::meshes::outlines::slices`

### Make a body of a mesh (`mesh_to_body`)

Makes a body of a mesh of triangles. Either every triangle becomes a flat face, those in one plane merged, or the planes, cylinders, cones, balls and rings behind the triangles are found and the exact part is built again, with smooth free surfaces over what is left.

- Built: one flat face for each triangle, neighbours in one plane merged; planes, cylinders, cones, balls recognised; free surfaces laid over it

**[Ball pivot from its triangle file](src/meshes/mesh_to_body/pivot.rs)** (`mesh_to_body_pivot`). A ball pivot on a round flange with countersunk screw holes, as a triangle file holds it: only flat triangles with short numbers. The kernel finds the planes, cylinders, cones, the ball and the two rounded rings behind them and builds the exact part again.

- Shows: planes, cylinders, cones, balls recognised
- Settings: Triangles around in the file 24 to 56; Radius of the ball 12 to 18 mm; Screw holes 3 to 6; Radius of the countersinks 4.5 to 6.5 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::meshes::to_body::body` `echoes_kernel::meshes::to_body::flat` `echoes_kernel::moved`

**[Faceted planter from a mesh](src/meshes/mesh_to_body/planter.rs)** (`mesh_to_body_planter`). A planter with a skin of slanted facets, saved as thousands of small triangles. Triangles that lie in one plane become one flat face, and the result is a true solid: a hollow for the plant and a drain hole are drilled into it, which a mesh could not take.

- Shows: one flat face for each triangle, neighbours in one plane merged
- Settings: Corners of the planter 5 to 8; Small triangles along each side 2 to 10; Radius of the hollow 20 to 29 mm; Depth of the hollow 30 to 62 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::hole::hole` `echoes_kernel::measure` `echoes_kernel::meshes::repair::repair` `echoes_kernel::meshes::to_body::flat` `echoes_kernel::moved` `echoes_kernel::topology`

**[Hand grip with finger grooves](src/meshes/mesh_to_body/grip.rs)** (`mesh_to_body_grip`). The handle of a tool as a file of triangles: an oval grip with hollows for the fingers and a round bore for the steel rod. The flat ends and the bore are found again, and smooth free surfaces are laid over the grooved skin, so that the result is an exact solid.

- Shows: free surfaces laid over it
- Settings: Finger grooves 3 to 5; Depth of the grooves 1 to 3.5 mm; Radius of the bore 4 to 8 mm; Corners of the file around 36 to 56
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::meshes::to_body::body` `echoes_kernel::meshes::to_body::flat` `echoes_kernel::moved`

### Repair a mesh (`mesh_repair`)

Takes a mesh of triangles as it comes from a file or a scanner and makes a solid of it. It joins points, turns triangles, drops doubles, closes holes and removes crossings.

- Built: close holes, join points, turn triangles, remove doubles and self-crossings

**[Scanned jug with holes](src/meshes/mesh_repair/jug.rs)** (`mesh_repair_jug`). A two-handled jug as a scanner leaves it: every triangle stands alone, some look inwards, some are there twice, the handles go through the wall and the belly has holes. The repair makes one solid of it.

- Shows: close holes, join points, turn triangles, remove doubles and self-crossings
- Settings: Holes in the belly 1 to 4; Radius of the holes 5 to 10 mm; Corners around the jug 36 to 60; Every how many triangles is turned 4 to 20
- Calls: `echoes_kernel::meshes::repair::faults` `echoes_kernel::meshes::repair::repair` `echoes_kernel::meshes::to_body::flat`

**[Toy truck made ready to print](src/meshes/mesh_repair/truck.rs)** (`mesh_repair_truck`). A toy truck as a drawing program saved it: blocks, wheels and axles that simply go through each other, some of them inside out. A printer would build all the walls inside; the repair leaves one skin around it all.

- Shows: close holes, join points, turn triangles, remove doubles and self-crossings
- Settings: Radius of the wheels 7 to 11 mm; Height of the load 8 to 20 mm; Some parts are inside out on or off; Saw plane across the truck -9 to 9 mm
- Calls: `echoes_kernel::meshes::repair::faults` `echoes_kernel::meshes::repair::repair` `echoes_kernel::meshes::repair::reversed` `echoes_kernel::meshes::to_body::flat` `echoes_kernel::meshes::unclean::join`

**[Chapel built from loose sheets](src/meshes/mesh_repair/chapel.rs)** (`mesh_repair_chapel`). A model of a chapel drawn wall by wall: every wall and roof is a sheet of its own, cut into squares of its own size, so the seams leave gaps and corners end on the sides of others. The repair sews them into one solid.

- Shows: close holes, join points, turn triangles, remove doubles and self-crossings
- Settings: Gap at the seams 0.5 to 1.6 mm; Size of the squares 6 to 11 mm; Some sheets look inwards on or off; Some triangles are there twice on or off
- Calls: `echoes_kernel::meshes::repair::faults` `echoes_kernel::meshes::repair::repair` `echoes_kernel::meshes::to_body::flat`

### Fewer or better triangles (`mesh_reduce`)

Works on a mesh of triangles: fewer of them, no farther from the old skin than a stated distance; even ones for a simulation; or a smoother skin with the same volume.

- Built: fewer triangles within a tolerance; even triangles; smoother surface

**[Boat propeller made light](src/meshes/mesh_reduce/propeller.rs)** (`mesh_reduce_propeller`). A propeller with a bored hub, drawn with far more triangles than its shape needs. Flat parts of the skin give up almost all of them, the curved blades keep what the tolerance asks for.

- Shows: fewer triangles within a tolerance
- Settings: Largest distance between the two skins 0.1 to 0.6 mm; Edges from this angle on stay 25 to 60 deg; Blades 3 to 5; Way of one turn 60 to 110 mm
- Calls: `echoes_kernel::meshes::reduce::reduce` `echoes_kernel::meshes::unclean::join`

**[Wrench meshed for a simulation](src/meshes/mesh_reduce/wrench.rs)** (`mesh_reduce_wrench`). A wrench with a ring end and an open end. The triangles of the exported part run from one end of a flat side to the other and no simulation likes them. Even triangles of one size replace them on the same skin.

- Shows: even triangles
- Settings: Wanted length of a side 3.6 to 6 mm; Largest distance from the exported skin 0.1 to 0.3 mm; Thickness of the wrench 5 to 9 mm; Width of the two openings 15 to 19 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::meshes::even::even`

**[Scanned angle bracket](src/meshes/mesh_reduce/bracket.rs)** (`mesh_reduce_bracket`). A bracket with two bores, scanned with a rough surface. Gentle smoothing takes the grain away and keeps the form as it is; the way for flat sides also makes its faces flat and its edges crisp. Volume stays.

- Shows: smoother surface
- Settings: Noise of the scanner 0.5 to 1 mm; Rounds of smoothing 5 to 11; Sides differ from this angle on 30 to 55 deg
- Calls: `echoes_kernel::cut` `echoes_kernel::meshes::even::even` `echoes_kernel::meshes::smooth::smooth`

**[Scanned duck decoy](src/meshes/mesh_reduce/duck.rs)** (`mesh_reduce_duck`). A carved duck as a hand scanner delivers it, prepared for printing in three steps: the grain goes, the net becomes even, and then only as many triangles stay as the shape needs.

- Shows: smoother surface; even triangles; fewer triangles within a tolerance
- Settings: Noise of the scanner 0.5 to 1 mm; Rounds of smoothing 4 to 14; Side of the even triangles 3.5 to 5.5 mm; Distance allowed to the light one 0.15 to 0.8 mm
- Calls: `echoes_kernel::meshes::even::even` `echoes_kernel::meshes::reduce::reduce` `echoes_kernel::meshes::smooth::smooth` `echoes_kernel::meshes::unclean::join`

### Parts and face groups of a mesh (`mesh_parts`)

Takes a mesh apart: into the pieces that hang together, or into groups of triangles whose directions differ by less than an angle. Any of them can be taken out or away.

- Built: separate pieces, groups of faces by angle, remove some

**[Planetary gear, printed in one go](src/meshes/mesh_parts/planetary.rs)** (`mesh_parts_planetary`). Sun, planets and ring with slanted double teeth, as they are printed: already inside each other, because nobody could put them together later. The file is one mesh without any parts. What hangs together by edges is one piece, so every wheel comes out by itself, and the specks beside them are left out by their size.

- Shows: separate pieces, groups of faces by angle, remove some
- Settings: Planets 2 to 4; Specks of dust 0 to 16; Gap between the teeth (mm) 0.2 to 0.7; Slant of the teeth 0 to 30 deg
- Calls: `echoes_kernel::meshes::groups` `echoes_kernel::meshes::unclean::touches` `echoes_kernel::surface::sew`

**[Bearing block, faces found again](src/meshes/mesh_parts/bearing_block.rs)** (`mesh_parts_bearing_block`). A file of triangles knows no faces. Neighbours whose directions differ by less than an angle become one group, and the groups are the faces that a person sees: the wall of a bore is one, however many flat strips it has. Any of them can be chosen, moved or taken away.

- Shows: separate pieces, groups of faces by angle, remove some
- Settings: Largest angle within a group 3 to 60 deg; Strips around a round wall 24 to 72; Diameter of the bore 20 to 36 mm; How far the groups move apart 4 to 20 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::meshes::groups` `echoes_kernel::meshes::repair::repair`

**[Scanned duck, freed from its table](src/meshes/mesh_parts/scanned_duck.rs)** (`mesh_parts_scanned_duck`). A scanner sees everything: the duck, the table on which it stands, and specks in the air that are not there. The table is one flat group that grows from one point on it, the specks are the small pieces. Both are taken away, and the hole that the table leaves is closed.

- Shows: separate pieces, groups of faces by angle, remove some
- Settings: Largest angle to the table 5 to 30 deg; Specks in the air 0 to 14; Radius of the table that was seen 44 to 56 mm
- Calls: `echoes_kernel::lattice::join_round` `echoes_kernel::lattice::mesh` `echoes_kernel::meshes::groups` `echoes_kernel::meshes::repair::repair`

### Hollow a mesh (`mesh_shell`)

Gives a mesh of triangles a wall of a given thickness: inside it, so that a solid part becomes hollow; around it, as a mould or a case; or along an open sheet, which becomes a plate.

- Built: wall of a given thickness inside or outside a mesh

**[Computer mouse printed hollow](src/meshes/mesh_shell/mouse.rs)** (`mesh_shell_mouse`). The shape of a computer mouse is modelled as one solid mesh of triangles. A wall inside turns it into a shell of even thickness, which prints faster and leaves room for the electronics. A wheel slot and a drain hole underneath open the shell.

- Shows: wall of a given thickness inside or outside a mesh
- Settings: Thickness of the wall 1.2 to 4 mm; Diameter of the drain hole 6 to 16 mm; Width of the wheel 5 to 9 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::meshes::to_body::flat` `echoes_kernel::meshes::wall::wall` `echoes_kernel::moved` `echoes_kernel::solid::pipe`

**[Padded case for a flask](src/meshes/mesh_shell/case.rs)** (`mesh_shell_case`). A glass flask travels in a foam case that follows its shape. The mesh of the flask gets a wall outside, which leaves a hollow exactly as large as the flask, and a plane through its axis makes two halves. The outer edges are round or sharp.

- Shows: wall of a given thickness inside or outside a mesh
- Settings: Thickness of the foam 4 to 10 mm; Sharp outer corners on or off; Facets around the flask 12 to 32
- Calls: `echoes_kernel::measure` `echoes_kernel::meshes::to_body::flat` `echoes_kernel::meshes::wall::wall` `echoes_kernel::moved`

**[Folded lampshade from a sheet](src/meshes/mesh_shell/shade.rs)** (`mesh_shell_shade`). A lampshade is drawn as a surface without thickness: an open mesh of triangles with folds all around. A wall of a given thickness inside it, outside it or on both sides makes it a plate with straight rims that can be printed.

- Shows: wall of a given thickness inside or outside a mesh
- Settings: Thickness of the wall 1 to 3 mm; Where the wall lies (on both sides, outside, inside); Folds 6 to 14
- Calls: `echoes_kernel::measure` `echoes_kernel::meshes::to_body::flat` `echoes_kernel::meshes::wall::wall` `echoes_kernel::moved`

### Lattices and volume bodies (`lattice`)

Makes a closed mesh of all points where a function in space is below 0: walls and halves of a gyroid, bars that repeat, or any mixture, alone or as the filling of a solid.

- Built: gyroid and strut lattices, by a function in space, as a mesh

**[Oil cooler with a gyroid core](src/meshes/lattice/cooler.rs)** (`lattice_cooler`). One thin wall in the shape of a gyroid divides the inside of the housing into two rooms that never meet. Hot oil flows through one and water through the other, everywhere only a wall apart.

- Shows: gyroid and strut lattices, by a function in space, as a mesh
- Settings: Size of a cell 22 to 27 mm; Thickness of the gyroid wall 2.6 to 3.6 mm; Thickness of the housing 2.5 to 4 mm
- Calls: `echoes_kernel::common` `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::lattice::fill_body` `echoes_kernel::lattice::join_round` `echoes_kernel::lattice::mesh` `echoes_kernel::lattice::skin` `echoes_kernel::measure` `echoes_kernel::pieces`

**[Light connecting rod](src/meshes/lattice/rod.rs)** (`lattice_rod`). The rod between a crank and a piston, printed in metal. Its shaft is a frame, and the window in the frame is filled with bars that repeat from cell to cell and grow into the metal around them.

- Shows: gyroid and strut lattices, by a function in space, as a mesh
- Settings: Kind of cell 1 to 4; Size of a cell 17 to 26 mm; Diameter of the bars 4 to 6 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::lattice::bars` `echoes_kernel::lattice::fill_body` `echoes_kernel::lattice::repeat` `echoes_kernel::lattice::struts` `echoes_kernel::measure`

**[Short hip joint with a porous stem](src/meshes/lattice/hip.rs)** (`lattice_hip`). The stem goes into the thigh bone. Its upper part has a coat full of pores, so that bone grows into it and holds it. Stem and coat are functions in space: round bars that flow into each other, and a skin whose cells lie around them.

- Shows: gyroid and strut lattices, by a function in space, as a mesh
- Settings: Rows of pores along the stem 2 to 4; Pores around the stem 5 to 8; Thickness of the coat 5 to 7 mm; Rounding between neck and stem 3 to 12 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::lattice::bars` `echoes_kernel::lattice::join_round` `echoes_kernel::lattice::mesh` `echoes_kernel::lattice::skin_by` `echoes_kernel::measure` `echoes_kernel::solid::sphere`

## Files

### STEP (`step`)

Writes bodies with their exact faces, names, colours and parts into a STEP file, the common language of CAD programs, and reads such files back.

- Built: read bodies with exact faces, names, colours, parts; write the same; read curves on surfaces, single curves and points; dimensions and tolerances (AP242); damaged files and faces that share no edges; every kind of surface and curve; units; assemblies, mirrored places and copies; faces around the tips of a surface; read layers; read materials; read checking values; read hidden things; read documents; write layers; write materials; write checking values; write single curves and points; write hidden things

**[Swivel caster](src/files/step/caster.rs)** (`step_caster`). A wheel that turns under a trolley. Its parts have names and colours, and the four screws are one part in four places. The whole assembly is written to a STEP file and read again, and the second caster is what came out of the file.

- Shows: read bodies with exact faces, names, colours, parts; write the same
- Settings: Radius of the wheel 32 to 55 mm; Width of the wheel 22 to 40 mm; Swivel of the fork -90 to 90 deg; Read parts pulled apart 0 to 30 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::moved` `echoes_kernel::turn`

**[Valve body from its own file](src/files/step/valve_body.rs)** (`step_valve_body`). A pipe fitting with three flanges. It is written to a STEP file, and the file is read again. The body that comes back is exact, so it can be worked on: here it gets its bolt holes and is cut in half to show the passages.

- Shows: read bodies with exact faces, names, colours, parts; write the same
- Settings: Bore of the passage 14 to 26 mm; Pairs of bolt holes in each flange 2 to 4; Thickness of a flange 6 to 14 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::moved`

**[Twisted perfume bottle](src/files/step/twisted_bottle.rs)** (`step_twisted_bottle`). A star-shaped bottle whose top is turned against its foot, so its sides wind around it. Such winding faces are free forms, described by splines. The bottle, its shoulder and its cap are written to a STEP file and read again: the free forms come back as they were, not as flat pieces.

- Shows: read bodies with exact faces, names, colours, parts; write the same
- Settings: Twist from bottom to top 30 to 90 deg; Points of the star 4 to 6; Height of the glass 36 to 52 mm; Cap of the read bottle lifted 0 to 24 mm
- Calls: `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::cone` `echoes_kernel::solid::loft_with` `echoes_kernel::turn`

**[Bearing flange with its tolerances](src/files/step/bearing_flange.rs)** (`step_bearing_flange`). A flange that carries a shaft, with two gauge pins for its dowel holes. Sizes with fits, positions, flatness, run-out and three datums are written into a STEP file of AP242, and the file is read again. The colours and the drawing signs are made from what was read, not from what was put in.

- Shows: dimensions and tolerances (AP242)
- Settings: Diameter of the bore and the shaft 20 to 36 mm; Mounting holes 3 to 6; Position tolerance of the mounting holes 0.05 to 0.5 mm; Height of the letters 4 to 6 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::drawing::notes` `echoes_kernel::file::exact` `echoes_kernel::join`

**[Coped branch with its marking-out](src/files/step/coped_branch.rs)** (`step_coped_branch`). A branch is cut so that it sits on a header pipe. The STEP file also holds the cut as a curve on the surface of the branch, centre lines and a scribed line as single curves, and punch marks as single points. The design writes the curve on the surface into the file text itself, then reads all of it.

- Shows: read curves on surfaces, single curves and points; write single curves and points
- Settings: Outer diameter of the header 56 to 80 mm; Outer diameter of the branch 30 to 50 mm; Punch marks around the cut 4 to 12
- Calls: `echoes_kernel::cut` `echoes_kernel::file::exact`

### STL (`stl`)

Writes the triangles of bodies into an STL file, the usual input of a 3D printer, as numbers or as text and as fine as one wants, and reads such files. They know no colours, and their unit stands only in the header.

- Built: write, binary; write as text, with chosen fineness; read, binary and text

**[Printable coat hook](src/files/stl/coat_hook.rs)** (`stl_coat_hook`). A double coat hook for the wall, lying flat on the print bed so that its layers follow the curves and it does not break. It is written as an STL file, and the second hook has its corners from the triangles of that file.

- Shows: write, binary
- Settings: Width of the hook 12 to 28 mm; Radius of the big hook 14 to 28 mm; Screw holes 4 to 7 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::solid`

**[Faceted planter](src/files/stl/planter.rs)** (`stl_planter`). A plant pot in the low-poly style, made of rings of corners with flat triangles between them. Because every face is flat, the STL file holds it without any loss: the volume read from its bytes is that of the body. The thin lines are the sides of the triangles in the file.

- Shows: write, binary
- Settings: Corners of each ring 5 to 12; Twist from ring to ring 0 to 36 deg; Height of the pot 50 to 100 mm; Plant in the pot on or off
- Calls: `echoes_kernel::measure` `echoes_kernel::solid::cone` `echoes_kernel::surface::sew`

**[Printed gear, inches or millimetres](src/files/stl/gear_units.rs)** (`stl_gear_units`). An STL file has no unit, only numbers. The gear is written in the chosen unit and the header names it. A slicer that reads the numbers as millimetres gets an inch file 25.4 times too small: that tiny gear stands beside the right one.

- Shows: write, binary
- Settings: Unit of the file (millimetres, inches); Teeth 12 to 32; Size of a tooth (module) 2 to 4 mm; Thickness 6 to 16 mm
- Calls: `echoes_kernel::join` `echoes_kernel::measure`

**[Hand bells, coarse and even](src/files/stl/hand_bell.rs)** (`stl_hand_bell`). One brass bell, three times. On the left the exact body. In the middle what comes back out of an STL file that was written as text with a chosen distance and angle, on the right out of one that also limits how long the side of a triangle may be.

- Shows: write as text, with chosen fineness; read, binary and text
- Settings: Farthest from the surface 0.02 to 2 mm; Largest angle between neighbours 8 to 45 deg; Longest side in the right bell 5 to 25 mm; Written as (text, binary); Handles on or off
- Calls: `echoes_kernel::file::stl` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::meshes` `echoes_kernel::moved` `echoes_kernel::solid::cone` `echoes_kernel::solid::revolve` `echoes_kernel::solid::sphere`

**[Shelf brackets from an old file](src/files/stl/shelf_bracket.rs)** (`stl_shelf_bracket`). All that is left of a shelf bracket is an STL file in inches, with three bodies that only overlap. It is read, its triangles become flat faces again, the three bodies one solid, and that gets the screw holes that it never had. An STL file alone cannot be drilled.

- Shows: read, binary and text
- Settings: The old file is (text, binary); Length of the arm 130 to 240 mm; Diameter of the screws 3.5 to 6 mm; Screws in the wall plate 2 to 3; Shelf on or off
- Calls: `echoes_kernel::file::stl` `echoes_kernel::hole::hole` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::meshes` `echoes_kernel::moved` `echoes_kernel::topology`

### 3MF (`3mf`)

Writes a 3MF file for a 3D printer: every body once with its name and colour, single faces in a colour of their own, and the places where the bodies stand. Reads such files too, with colours, assemblies, beams and slices.

- Built: write with names and colours; read

**[House number sign](src/files/three_mf/house_sign.rs)** (`3mf_house_sign`). A sign for a two-colour print. The plate with its rim is one object, the number another one with its own colour, and the single top face of the rim is painted in that colour too. The sign on the screen takes its colours, and the painted face, from what is read back out of the written file.

- Shows: write with names and colours
- Settings: House number 1 to 199; Colour of the number (White, Yellow, Red); Height of the number and the rim 1 to 4 mm
- Calls: `echoes_kernel::file` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::topology` `echoes_kernel::turn`

**[Print plate of toy cars](src/files/three_mf/car_kit.rs)** (`3mf_car_kit`). All parts for one to three toy cars, laid out on a print bed. The file holds a chassis, a cab, a wheel and an axle once each, with their names and colours, and a list of places where they stand. The print plate on the screen is built from the places read back out of the file.

- Shows: write with names and colours
- Settings: Cars on the plate 1 to 3; Radius of a wheel 9 to 13 mm; Colour of the cab (Red, Green, Yellow)
- Calls: `echoes_kernel::file` `echoes_kernel::moved` `echoes_kernel::topology` `echoes_kernel::turn`

**[Jigsaw puzzle](src/files/three_mf/jigsaw.rs)** (`3mf_jigsaw`). A small puzzle with a picture of a house, a meadow, the sky and the sun. Each piece is one object with a name; its sides are wooden and its single top face has a colour of its own. One piece is placed above the others. The puzzle on the screen is put together from the places and colours read out of the file.

- Shows: write with names and colours
- Settings: Pieces across 2 to 5; Pieces up 2 to 4; Which piece is lifted 1 to 4; How high it is lifted 8 to 45 mm
- Calls: `echoes_kernel::file` `echoes_kernel::moved` `echoes_kernel::topology`

**[Climbing dome of beams](src/files/three_mf/climbing_dome.rs)** (`3mf_climbing_dome`). The dome of a playground as a 3MF file with a beam lattice: a list of knots, the pairs of them that a bar joins, and one radius each for bars and balls. The coloured panels are closed bodies of triangles, and one foot stands in the file once and is used again under each knot on the ground.

- Shows: read
- Settings: Steps along each side 1 to 3; Radius of the dome 1100 to 1900 mm; Thickness of the bars 32 to 54 mm; Coloured panels on or off
- Calls: `echoes_kernel::meshes` `echoes_kernel::moved` `echoes_kernel::solid::sphere`

### GLB (`gltf`)

Writes the bodies of a design with their names, colours and places into one GLB file for a 3D viewer. A body that stands at many places is stored once. The numbers in it stay in millimetres with z up, and the file says so. Reads GLB and glTF files of other programs too.

- Built: write; read

**[Chess set](src/files/gltf/chess.rs)** (`gltf_chess`). A board with all its pieces, written as a GLB file. The file holds one pawn in each colour and one square of each shade, and says with a matrix where each copy stands. What is drawn here stands where the matrices read back from the file put it.

- Shows: write
- Settings: Moves played 0 to 6; Size of a square 34 to 60 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::pattern` `echoes_kernel::turn`

**[Table and chairs](src/files/gltf/dining_set.rs)** (`gltf_dining_set`). A dining table and its chairs written as one GLB file with a wooden, a coloured and a steel look. The file stores one chair leg, one back post, one slat and one seat; each chair is made of places of those. The furniture on screen is put where the matrices read from the file say.

- Shows: write
- Settings: Chairs 2 to 6; Length of the table 1200 to 1800 mm; Colour of the seats (Red, Blue, Green)
- Calls: `echoes_kernel::solid::cone` `echoes_kernel::turn`

**[Lamp with a glass shade](src/files/gltf/table_lamp.rs)** (`gltf_table_lamp`). The shade is a ring of flat glass panes in two shades, held by metal strips. The GLB file stores one pane of each shade and one strip, and turns them around the lamp. It marks the glass as see-through, which a viewer needs to draw it that way.

- Shows: write
- Settings: Panes of the shade 6 to 14; Radius of the shade below 100 to 170 mm; Colour of the glass (Clear and amber, Green, Blue)
- Calls: `echoes_kernel::solid::sphere` `echoes_kernel::turn`

**[Robot arm from a glTF file](src/files/gltf/robot_arm.rs)** (`gltf_robot_arm`). An industrial arm as other programs store it: a glTF file in metres with y up, its numbers in a second file, and a chain of nodes in which each link stands in the coordinates of the one before. The reader follows the chain and gives every link its place in millimetres with z up.

- Shows: read
- Settings: Turn of the base -170 to 170 deg; Shoulder -40 to 80 deg; Elbow 10 to 130 deg; Wrist -90 to 90 deg; Line through the joints on or off
- Calls: `echoes_kernel::file::glb` `echoes_kernel::meshes` `echoes_kernel::moved`

### DXF (`dxf`)

Writes and reads DXF drawings in millimetres or inches: outlines for a laser or water jet cutter, exact arcs and splines, layers, line types, blocks, filled areas and dimensions with their arrows and words.

- Built: write closed outlines with exact arcs; write splines, layers, dimensions; read

**[Pencil box from plywood](src/files/dxf/pencil_box.rs)** (`dxf_pencil_box`). A box for a laser cutter. The five panels are drawn flat with their finger joints and written as one DXF file. Everything on the screen is made from the outlines read out of that file, and the area proves that the joints fill the walls without a gap and without overlap.

- Shows: write closed outlines with exact arcs
- Settings: Width of the box 70 to 130 mm; Height of the box 60 to 110 mm; Fingers on each joint 1 to 5; Panels pulled apart 0 to 20 mm
- Calls: `echoes_kernel::moved` `echoes_kernel::solid::cone`

**[Cylinder head gasket](src/files/dxf/head_gasket.rs)** (`dxf_head_gasket`). The seal between an engine block and its head. It is cut from thin sheet, so it is a drawing: every bore, bolt hole, water hole and oil slot is written into a DXF file with exact arcs. The gasket and the block below it are both made from the outlines read back out of that file.

- Shows: write closed outlines with exact arcs
- Settings: Cylinders in a row 1 to 4; Bore of a cylinder 42 to 56 mm; Water holes on or off; Gasket above the block 4 to 40 mm
- Calls: `echoes_kernel::curve` `echoes_kernel::solid::cone`

**[Bicycle chain ring](src/files/dxf/chain_ring.rs)** (`dxf_chain_ring`). The toothed wheel at the pedals, cut from 3 mm aluminium. Each tooth gap is an exact arc for the roller of the chain and each tooth tip is another arc. The wheel on the screen is made from the outlines read out of the written DXF file.

- Shows: write closed outlines with exact arcs
- Settings: Teeth 30 to 48; Spokes 3 to 6; Chain on the wheel on or off
- Calls: `echoes_kernel::curve` `echoes_kernel::measure`

**[Routing templates of an electric guitar](src/files/dxf/guitar_templates.rs)** (`dxf_guitar_templates`). The drawing from which a solid guitar body is made: the outline as one exact spline, the pockets for neck, pickups and controls with their depths, the holes, a dashed centre line and the dimensions, each kind in its own layer. The guitar is built from the file as it was read back.

- Shows: write splines, layers, dimensions; read
- Settings: Length of the body 420 to 460 mm; Half width at the waist 92 to 122 mm; Pickups 1 to 3; Knobs 1 to 3; Parts lifted off the body 0 to 80 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::cone`

**[Rear dropout of a bicycle frame](src/files/dxf/bicycle_dropout.rs)** (`dxf_bicycle_dropout`). The small plate that holds the rear wheel and the gear changer. The flat face of the plate is written as a drawing with its holes and slot, centre lines and six kinds of dimension, and the plate on the right is made again from the file as it was read.

- Shows: write splines, layers, dimensions; read
- Settings: Width of the axle slot 9 to 12 mm; Hanger hole below the axle 25 to 34 mm; Slope of the seat stay 40 to 65 deg; Thickness of the plate 5 to 8 mm; Oldest release of the format on or off
- Calls: `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::sketch::area_of_face` `echoes_kernel::solid::cone` `echoes_kernel::topology`

**[Clock dial from a sign maker's file](src/files/dxf/clock_dial.rs)** (`dxf_clock_dial`). A wall clock cut from a drawing that came from another program. The file counts in inches. Its roman numbers are blocks made of blocks, the minute marks are turned copies, one hand block is stretched into both hands, the star is a filled area, and every entity has a depth.

- Shows: read
- Settings: Hour 1 to 12; Minute 0 to 59; Numbers cut into the dial on or off; Size relative to the drawing 0.8 to 1.25 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::measure`

### Other formats (`other_files`)

Writes a finished sheet, with its views, sections, dimensions, parts list and title block, as an SVG or a PDF file for a printer, a plotter or an engraving machine. Arcs stay arcs, and the words of a PDF can be searched. Writes bodies with their names, looks, places and components as a USD file for programs that light, film or show scenes. Bodies with their exact faces also go out as IGES 5.3, as solids or as trimmed faces that are sewn again when read, with names, colours, parts and loose lines, and as the BREP text of OpenCascade, which keeps faces and parts but no names. Triangles go out and come in as OBJ, PLY and OFF files.

- Built: IGES in and out; OBJ, PLY, OFF in and out; SVG and PDF out; OpenCascade's own BREP text in and out; USD out
- Not built yet: SAT out; Fusion's own archive (F3D)

**[Workshop drawing of a pump cover](src/files/other_files/pump_cover.rs)** (`other_files_pump_cover`). The drawing that goes to the workshop with the order for a pump cover: the face with its bolt holes, the section through its axis with the bore and the spigot, the sizes, and the title block. It is written as a PDF or an SVG file, and the sheet on the board shows what those bytes hold.

- Shows: SVG and PDF out
- Settings: Written as (PDF, SVG); Bolt holes 3 to 8; Diameter of the flange 74 to 96 mm; Hidden lines in the front view on or off; Half section instead of a full one on or off
- Calls: `echoes_kernel::cut` `echoes_kernel::drawing::cut_sign` `echoes_kernel::drawing::hidden_lines` `echoes_kernel::drawing::notes::centre_mark` `echoes_kernel::drawing::notes::chain` `echoes_kernel::drawing::notes::diameter` `echoes_kernel::drawing::notes::hole_note` `echoes_kernel::drawing::notes::linear` `echoes_kernel::drawing::notes::pitch_circle` `echoes_kernel::drawing::section_view` `echoes_kernel::join` `echoes_kernel::moved` `echoes_kernel::solid`

**[Assembly sheet of a pulley block](src/files/other_files/pulley_block.rs)** (`other_files_pulley_block`). The sheet that goes into the box with a pulley block: every part moved along the axle, a trail back to where it belongs, a balloon with its number, and the list that says what each number is and how many there are. It is written as an SVG or a PDF file.

- Shows: SVG and PDF out
- Settings: Written as (SVG, PDF); Distance between the parts 17 to 24 mm; Trails on or off; Balloons and parts list on or off
- Calls: `echoes_kernel::drawing::exploded` `echoes_kernel::moved`

**[Sundial dial plate](src/files/other_files/sundial.rs)** (`other_files_sundial`). A horizontal sundial for a garden. Where each hour line lies depends on the latitude of the garden, so the plate is drawn for it and written as an SVG or a PDF file that the engraver feeds to the machine. The lines and numerals on the brass are read back out of that file.

- Shows: SVG and PDF out
- Settings: Latitude of the garden 35 to 62 deg; Marks between the hours (half hours, quarter hours, none); Written as (SVG, PDF); Motto below on or off
- Calls: 

**[Model lighthouse with painted bands](src/files/other_files/lighthouse.rs)** (`other_files_lighthouse`). A lighthouse for a model landscape, written as a USD file for a program that lights and films scenes. The tower is one body; every second band of it is a face with a look of its own, which the file keeps as a set of triangles of the one mesh. A railing post and a window are stored once and stand in many places.

- Shows: USD out
- Settings: Bands of the tower 3 to 9; Height of the tower 140 to 210 mm; Posts of the railing 8 to 20; Colour of the bands (Red, Blue, Black)
- Calls: `echoes_kernel::file::usd` `echoes_kernel::solid::cuboid` `echoes_kernel::solid::sphere` `echoes_kernel::solid::torus` `echoes_kernel::topology` `echoes_kernel::turn`

**[Skateboard in components](src/files/other_files/skateboard.rs)** (`other_files_skateboard`). A skateboard for a film scene. The USD file keeps its build: the board has two trucks, each truck has two wheels, and each wheel a tyre, two bearings and a nut. Every one of these groups has a name and a place, so that somebody can turn a wheel or take a truck away. The tape on the deck is one face with its own look.

- Shows: USD out
- Settings: Deck raised by 0 to 90 mm; Radius of a wheel 25 to 32 mm; Distance between the axles 320 to 400 mm; Colour of the tyres (Yellow, Red, Green)
- Calls: `echoes_kernel::file::usd` `echoes_kernel::topology` `echoes_kernel::turn`

**[Spectacles for trying on](src/files/other_files/spectacles.rs)** (`other_files_spectacles`). Spectacles as a shop sends them to a phone, where one tries them on with the camera: packed as one USDZ file. Rim, lens, temple, hinge and nose pad are in it once. The other side of the face is the same five bodies at mirrored places, and the lenses are see-through.

- Shows: USD out
- Settings: Width of a lens 44 to 56 mm; Width of the bridge 14 to 22 mm; Length of a temple up to the ear 85 to 110 mm; Frame (Black, Red, Wood); Sunglasses on or off
- Calls: `echoes_kernel::cut` `echoes_kernel::file::usd` `echoes_kernel::join` `echoes_kernel::mirror` `echoes_kernel::moved` `echoes_kernel::solid::cuboid` `echoes_kernel::solid::pipe`

**[Universal joint sent in inches](src/files/other_files/cardan_joint.rs)** (`other_files_cardan_joint`). Two forks, a cross and four bearing caps carry a turning shaft around a bend. The assembly is written as an IGES file of solids in inches, with names, colours and the centre lines of the shafts and journals, and read again. All that you see came out of the file.

- Shows: IGES in and out
- Settings: Bend of the joint 0 to 30 deg; Diameter of the journals 10 to 14 mm; Bore of the shaft ends 12 to 18 mm; Bearing caps pulled out 0 to 30 mm
- Calls: `echoes_kernel::file::iges` `echoes_kernel::moved` `echoes_kernel::turn`

**[Pump impeller sent as loose faces](src/files/other_files/impeller.rs)** (`other_files_impeller`). The wheel of a water pump with backward-curved, twisted blades on a disc. It is written to IGES as trimmed faces, each with borders of its own, as older programs read them. The reader sews them into a solid again.

- Shows: IGES in and out
- Settings: Blades 5 to 8; Radius of the wheel 50 to 70 mm; Sweep of a blade 30 to 75 deg; Lean of a blade at the eye 0 to 25 deg
- Calls: `echoes_kernel::cut` `echoes_kernel::file::iges` `echoes_kernel::join` `echoes_kernel::moved` `echoes_kernel::solid::loft`

**[Bench vice sent as BREP text](src/files/other_files/bench_vice.rs)** (`other_files_bench_vice`). A vice with a sliding jaw, a screw with a sliding handle, two jaw plates held by four countersunk screws and two bolt-on feet, the right one the mirror image of the left. It is written as the BREP text of OpenCascade and read again. The format keeps exact faces and places, but no names or colours.

- Shows: OpenCascade's own BREP text in and out
- Settings: Opening of the jaws 0 to 50 mm; Width of the jaws 60 to 100 mm; Turn of the screw -90 to 90 deg; Handle slid to one side -28 to 28 mm
- Calls: `echoes_kernel::file::brep` `echoes_kernel::moved`

**[Toy sailing boat out of three files](src/files/other_files/sailing_boat.rs)** (`other_files_sailing_boat`). The hull goes out as an OFF file and comes in again, the sails as a PLY file, and everything on deck as an OBJ file with its materials beside it. Only the OBJ file knows names and colours; the other two are one heap of triangles each. What one sees is made from what was read.

- Shows: OBJ, PLY, OFF in and out
- Settings: Length of the hull 170 to 280 mm; Height of the mast 180 to 270 mm; Belly of the sails 4 to 28 mm; Numbers in the files (millimetres, inches); PLY file as (numbers, text)
- Calls: `echoes_kernel::file::obj` `echoes_kernel::file::off` `echoes_kernel::file::ply` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::meshes`

## Sheet metal

### Flanges (`flange`)

A flange turns up a strip of a flat sheet. One can make it at an edge, along a whole line at once, or at several edges with the corners closed, and the flat pattern follows.

- Built: flat sheet from an outline; along an open line with bends (contour flange); at an edge, with angle, height, relief and corner

**[Electronics enclosure](src/sheet_metal/flange/enclosure.rs)** (`flange_enclosure`). A case for a circuit board made of two sheets. Each starts as a flat outline with vent slots, and one step turns up all four walls, shortens them at the corners and closes the corners. The plugs go through openings that are cut in one of the walls.

- Shows: flat sheet from an outline; at an edge, with angle, height, relief and corner
- Settings: Height of the walls 22 to 45 mm; Corners of the walls (overlap, meet); Cut at the corners of the floor (none, round, square); Thickness of the sheet 1 to 2 mm; Lift of the lid 0 to 80 mm
- Calls: `echoes_kernel::examine` `echoes_kernel::moved`

**[Cable tray](src/sheet_metal/flange/tray.rs)** (`flange_tray`). A tray that carries cables under a ceiling. The whole cross section is drawn as one open line, and one contour flange makes the sheet along it: every corner becomes a bend. Slots for cable ties are cut through the floor and the walls in the flat pattern.

- Shows: along an open line with bends (contour flange)
- Settings: Width of the floor 50 to 100 mm; Height of the walls 18 to 45 mm; Lip that turns in at the top 6 to 14 mm; Rows of slots 2 to 7; Thickness of the sheet 1 to 2 mm
- Calls: `echoes_kernel::examine` `echoes_kernel::moved`

**[Motor bracket](src/sheet_metal/flange/bracket.rs)** (`flange_bracket`). A bracket for a small motor, bent from one sheet. The base has round corners and slots for screws, the motor hangs on an upright flange, and two low flanges stiffen the sides. None of the flanges takes a whole edge, so a relief cut beside each bend keeps the sheet next to it flat.

- Shows: flat sheet from an outline; at an edge, with angle, height, relief and corner
- Settings: Form of the relief cuts (round, straight, pointed, tear); Width of the relief cuts 3 to 7 mm; Angle of the side flanges 45 to 120 deg; Height of the upright flange 56 to 75 mm; Thickness of the sheet 1.5 to 3 mm
- Calls: `echoes_kernel::examine`

### Sheet between two outlines (`lofted_flange`)

A lofted flange is one sheet between two outlines in parallel planes, rolled or folded in facets: transition ducts, hoods, hoppers and chutes. It unrolls into its flat pattern without any stretching.

- Built: bent or folded in facets

**[Square to round duct transition](src/sheet_metal/lofted_flange/duct_transition.rs)** (`lofted_flange_duct_transition`). The piece of a ventilation duct that leads from a square opening into a round pipe. It is one sheet: flat triangles between narrow facets, each crease one stroke of the press brake, and one seam down the front.

- Shows: bent or folded in facets
- Settings: Facets in each corner 3 to 8; Height of the transition 120 to 280 mm; Diameter of the round pipe 100 to 220 mm; Width of the open seam 0 to 8 mm
- Calls: 

**[Extractor hood](src/sheet_metal/lofted_flange/cooker_hood.rs)** (`lofted_flange_cooker_hood`). The canopy of an extractor hood is one rolled sheet: it leads from a wide rectangle with round corners to a round pipe that sits near the wall, so the front is shallow and the back is steep. A straight rim below and the pipe above are lofted flanges too.

- Shows: bent or folded in facets
- Settings: How far the pipe sits behind the middle 0 to 130 mm; Height of the canopy 160 to 320 mm; Diameter of the pipe 120 to 180 mm; Width of the open seam 0 to 8 mm
- Calls: 

**[Grain scoop](src/sheet_metal/lofted_flange/grain_scoop.rs)** (`lofted_flange_grain_scoop`). The shovel of a scoop for flour or grain is one sheet between two open outlines: a U with low sides at the mouth and a narrower one with high sides at the back. It is rolled smooth, or folded on a press brake.

- Shows: bent or folded in facets
- Settings: How the round bottom is made (rolled, folded); Facets in each quarter when folded 2 to 6; Radius of the bottom at the mouth 40 to 60 mm; Height of the sides at the back 20 to 45 mm; Length of the shovel 130 to 220 mm
- Calls: `echoes_kernel::solid::sphere`

### Hem (`hem`)

A hem turns the edge of a sheet back on itself. It makes the edge stiff and safe to touch, and a rolled or rope hem holds a pin or a wire.

- Built: flat, open, rolled, teardrop, rope, double

**[Door hinge](src/sheet_metal/hem/hinge.rs)** (`hem_hinge`). A hinge of two leaves of sheet metal. A rolled hem curls one edge of each leaf into a tube, and notches cut the tube into knuckles. The knuckles of the two leaves interlock, and a steel pin holds them together.

- Shows: flat, open, rolled, teardrop, rope, double
- Settings: Knuckles 3 to 7; How far a knuckle is rolled 240 to 295 deg; How far the hinge is open 0 to 110 deg; How far the pin is pulled out 0 to 50 mm; Thickness of the sheet 1 to 2 mm
- Calls: `echoes_kernel::examine` `echoes_kernel::moved` `echoes_kernel::turn`

**[The six hems side by side](src/sheet_metal/hem/samples.rs)** (`hem_samples`). Six strips of sheet, each held by a block of wood and each with another hem at its end: flat, open, rolled, teardrop, rope and double. The hems are short pieces, so that one looks straight into their sections; the rolled and the rope hem hold a wire.

- Shows: flat, open, rolled, teardrop, rope, double
- Settings: Inner radius of the round hems 2 to 4 mm; Gap between the layers 0.3 to 1.5 mm; Thickness of the sheet 1 to 2 mm; Turn the hems up on or off; Wires in the rolled and the rope hem on or off
- Calls: `echoes_kernel::examine`

**[Dustpan](src/sheet_metal/hem/dustpan.rs)** (`hem_dustpan`). A dustpan from one sheet. Its three walls are flanges whose side walls slope down to the front. Every rim that a hand can touch is turned back: a hem along the top of each wall, and a flat hem at the mouth that sweeps up dirt.

- Shows: flat, open, rolled, teardrop, rope, double
- Settings: Hem at the rim of the walls (open, flat, rolled); Radius of the open or rolled hem 1 to 3 mm; Turn the rim hems outwards on or off; Height of the back wall 36 to 65 mm; Thickness of the sheet 0.8 to 1.6 mm
- Calls: `echoes_kernel::examine`

### Fold and unfold (`fold`)

Bends a flat sheet along lines and unfolds it again into the pattern that is cut out, with its bend lines and marks for the press brake. Cuts made in the flat sheet run on across the bends.

- Built: bend along a line; unfold with K factor, fold back; flat pattern with bend lines; join two sheets by a bend; marks for a press brake; solid of even thickness to sheet metal

**[Folded phone stand](src/sheet_metal/fold/phone_stand.rs)** (`fold_phone_stand`). A phone stand bent from one strip of aluminium sheet with four bends. The cable slot is cut while the strip is flat and runs on across two of the bends, and the flat strip beside it shows where each bend line lies.

- Shows: bend along a line; unfold with K factor, fold back; flat pattern with bend lines
- Settings: Share of the fold that is made 0 to 1; K factor 0.3 to 0.5; Angle of the backrest 55 to 72 deg; Thickness of the sheet 1 to 2 mm
- Calls: `echoes_kernel::measure`

**[Slotted cable tray](src/sheet_metal/fold/cable_tray.rs)** (`fold_cable_tray`). A cable tray with inward lips whose sheet is bent along four lines. It is unfolded, the slots and the screw holes are cut into the flat sheet, and folded back the slots lie across the corners without a distorted edge.

- Shows: bend along a line; unfold with K factor, fold back; flat pattern with bend lines
- Settings: Length of the tray 160 to 300 mm; Straight height of the walls 28 to 50 mm; Inner radius of the bends 1 to 5 mm; K factor 0.3 to 0.5
- Calls: `echoes_kernel::measure`

**[Wall shelf from two sheets](src/sheet_metal/fold/wall_shelf.rs)** (`fold_wall_shelf`). A shelf board and a back plate, drawn as two separate sheets, are joined into one bent part with a front lip. The flat pattern gets V notches at the ends of its bend lines and engraved marks, so that it can be laid into a press brake.

- Shows: bend along a line; join two sheets by a bend; marks for a press brake; flat pattern with bend lines
- Settings: Depth of the board before the lip is bent 80 to 150 mm; Height of the back plate 60 to 120 mm; Gap between the two sheets before joining 8 to 40 mm; Marks on the flat pattern (ends of the lines, lines across, whole lines); Depth of the notches 1.5 to 5 mm
- Calls: `echoes_kernel::measure`

**[Parts bin from a solid](src/sheet_metal/fold/from_solid.rs)** (`fold_from_solid`). A bin with a low front for small parts is first drawn as a plain solid: a block, hollowed, with a lower front and two holes to hang it up. Its four upright corners are ripped, and the solid becomes a bent sheet with a flat pattern.

- Shows: unfold with K factor, fold back
- Settings: Thickness of the walls 1 to 2 mm; Inner radius of the bends 0.5 to 4 mm; K factor 0.3 to 0.5; Height of the front wall 24 to 60 mm; Width of the rips 0.3 to 2 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::sheet_metal::rip_edge` `echoes_kernel::sheet_metal::wall_thickness` `echoes_kernel::topology`

### Corners and rips (`sheet_corner`)

Closes or overlaps the corner between two walls, rips a thin-walled body open along an edge, a face or between two points, and rounds or bevels the corners of a sheet.

- Built: close or overlap a corner; rip along an edge, a face or between two points; round and bevel corners of the sheet

**[Junction box with closed corners](src/sheet_metal/sheet_corner/junction_box.rs)** (`sheet_corner_junction_box`). A box for terminals folded from one sheet: four walls are bent up at once, and at each corner the two walls are left open, brought together with a gap, or laid one over the other. A lid with round corners lies beside it.

- Shows: close or overlap a corner; round and bevel corners of the sheet
- Settings: Corners of the walls (overlap, meet, open); Gap at the corners 0.6 to 3 mm; Relief in the corners of the floor (round, square, plain); Height of the walls 20 to 45 mm; Radius of the lid corners 3 to 14 mm
- Calls: `echoes_kernel::measure` `echoes_kernel::moved`

**[Feed chute ripped from a duct](src/sheet_metal/sheet_corner/feed_chute.rs)** (`sheet_corner_feed_chute`). A tapered duct with thin walls is ripped open: the whole top face is taken off to make a trough, a seam along one lower edge lets the sheet be unrolled, and a slit across the floor lets fine dust fall through.

- Shows: rip along an edge, a face or between two points
- Settings: Width of the rips 2 to 6 mm; Thickness of the walls 1 to 3 mm; Taper of the walls 0 to 6 deg; Slope of the chute 10 to 30 deg
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::sheet_metal::rip_between` `echoes_kernel::sheet_metal::rip_edge` `echoes_kernel::sheet_metal::rip_face` `echoes_kernel::solid::extrude` `echoes_kernel::solid::sphere` `echoes_kernel::topology`

**[Sensor bracket with shaped corners](src/sheet_metal/sheet_corner/sensor_bracket.rs)** (`sheet_corner_sensor_bracket`). A small bracket that holds a round proximity sensor: its upright is bent up from the base, the corners of the upright are rounded so that nothing catches on them, and the corners of the base are bevelled for the screws.

- Shows: round and bevel corners of the sheet
- Settings: Radius of the upright corners 3 to 18 mm; Bevel along the base 4 to 22 mm; Bevel across the base 4 to 14 mm; Diameter of the sensor 12 to 24 mm
- Calls: 

### Punches and pressed forms (`sheet_form`)

A punching machine cuts holes of common shapes, one by one or in rows, and presses louvres, beads, domes, bridges, dimples and collars into the flat sheet before it is bent.

- Built: louvre, bead, dome, bridge, dimple, collar; punches, one by one and in rows

**[Door of an electrical cabinet](src/sheet_metal/sheet_form/cabinet_door.rs)** (`sheet_form_cabinet_door`). The door is punched and pressed while flat: louvres in two fields let the air through and keep dripping water out, dimples sink the screws of the hinges, bridges behind the door hold cable ties, and collars carry the threads for the plate of the lock. Then its four sides are bent back.

- Shows: louvre, bead, dome, bridge, dimple, collar; punches, one by one and in rows
- Settings: How far the door is open 0 to 100 deg; Louvres in each field 2 to 5; Height of the louvres 3 to 7 mm; Depth of the bent sides 12 to 20 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::sheet_metal::rows`

**[Loudspeaker grille](src/sheet_metal/sheet_form/speaker_grille.rs)** (`sheet_form_speaker_grille`). A square sheet covers a loudspeaker. Rows of holes in a round field let the sound through, a dome keeps the middle away from the cone, four beads make a stiff frame, and the screws sit sunk in dimples.

- Shows: louvre, bead, dome, bridge, dimple, collar; punches, one by one and in rows
- Settings: Shape of the holes (round, hexagon, square); Step between the holes 8 to 12 mm; Height of the beads 1.5 to 3.5 mm; Height of the dome 3 to 8 mm; Lift of the grille 0 to 70 mm
- Calls: `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::sheet_metal::rows` `echoes_kernel::solid::cone`

**[Ventilated cabinet cover](src/sheet_metal/sheet_form/ventilated_cover.rs)** (`sheet_form_ventilated_cover`). The cover of a control cabinet, punched and pressed while flat and then bent: louvres let warm air out, a bead stiffens the middle, two collars give a screw thread something to hold, and a perforated field lets the air in.

- Shows: louvre, bead, dome, bridge, dimple, collar; punches, one by one and in rows
- Settings: Number of louvres 3 to 5; Height of the louvres 3 to 6 mm; Height of the walls 14 to 36 mm; Angle of the walls 60 to 90 deg
- Calls: `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::sheet_metal::rows`

## Free forms by hand

### Sculpted bodies (`tspline`)

A rough cage of points and flat faces carries a smooth surface, as if a cloth were pulled tight inside of it. One begins with a simple cage, pulls points, divides faces, makes edges sharp, mirrors one half, and the surface follows. The result is an exact body of spline faces, which every other operation takes.

- Built: control cage with smooth surface (subdivision): start shapes, pull, divide, crease, mirror; as an exact body of spline faces

**[Milk jug](src/free_forms/tspline/jug.rs)** (`tspline_jug`). A jug sculpted from one cage. An outline turned in twelve steps is the start; two points of the rim are pulled out for the spout, the skin gets a wall, the edge of the foot is made sharp, and a handle grows out of two faces of the outer wall until a bridge joins them.

- Shows: control cage with smooth surface (subdivision): start shapes, pull, divide, crease, mirror; as an exact body of spline faces
- Settings: Radius of the belly 40 to 58 mm; Reach of the spout 8 to 36 mm; Distance of the handle 30 to 48 mm; Thickness of the wall 3 to 6 mm; Sharp edge at the foot on or off
- Calls: `echoes_kernel::cut` `echoes_kernel::form::bridge` `echoes_kernel::form::crease` `echoes_kernel::form::extrude_faces` `echoes_kernel::form::faces_with` `echoes_kernel::form::move_faces` `echoes_kernel::form::pull_soft` `echoes_kernel::form::smooth_body` `echoes_kernel::form::thicken` `echoes_kernel::form::turned` `echoes_kernel::moved` `echoes_kernel::scale` `echoes_kernel::turn`

**[Bicycle saddle](src/free_forms/tspline/saddle.rs)** (`tspline_saddle`). Only the left half of the saddle is shaped, from a flat sheet of 6 by 3 faces. The mirror adds the right half, so both meet without a seam. The groove and the raised tail are pulled afterwards on one side only, and the other side follows.

- Shows: control cage with smooth surface (subdivision): start shapes, pull, divide, crease, mirror; as an exact body of spline faces
- Settings: Width at the back 130 to 180 mm; Depth of the groove 0 to 14 mm; Height of the tail 0 to 25 mm; Thickness 4 to 7 mm; Sharp edge below on or off
- Calls: `echoes_kernel::form::crease_border` `echoes_kernel::form::mirrored_half` `echoes_kernel::form::sheet` `echoes_kernel::form::smooth_body` `echoes_kernel::form::thicken` `echoes_kernel::form::unsharp_points` `echoes_kernel::measure` `echoes_kernel::moved`

**[Side table with a branching foot](src/free_forms/tspline/table.rs)** (`tspline_table`). The foot is drawn as straight links between points with a radius each. A skin of flat faces grows around them, and its smooth surface runs from every leg over the trunk into every branch without an edge. The exact body is then cut flat, for the floor and for the glass.

- Shows: control cage with smooth surface (subdivision): start shapes, pull, divide, crease, mirror; as an exact body of spline faces
- Settings: Legs 3 to 5; Branches 3 to 5; Height 400 to 560 mm; Spread of the legs 150 to 220 mm; Half width of the trunk 18 to 28 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::form::along_normals` `echoes_kernel::form::pipe` `echoes_kernel::form::smooth_body`

**[Chair with a moulded shell](src/free_forms/tspline/chair.rs)** (`tspline_chair`). One flat sheet of 10 by 6 faces is bent into seat and back. The support for the small of the back needs finer points, but only there: rows of points that end in the middle of faces, T-junctions, are added without moving the surface, and then pulled forward. A slot as a grip is cut into the exact body.

- Shows: control cage with smooth surface (subdivision): start shapes, pull, divide, crease, mirror; as an exact body of spline faces
- Settings: Support of the back 0 to 35 mm; Raised sides of the seat 0 to 45 mm; Width of the seat 380 to 480 mm; Thickness of the shell 6 to 12 mm; Length of the grip 90 to 150 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::form::pipe` `echoes_kernel::form::sheet` `echoes_kernel::form::smooth_body` `echoes_kernel::form::thicken` `echoes_kernel::form::unsharp_points` `echoes_kernel::measure`

## Other steps of a document

### Bodies put in from outside (`base_feature`)

Takes a body that a program has computed, point by point, into the design. From then on it is a body like any other: it can be drilled, cut, joined and measured.

- Built: a body made by a program, put into the design; a step of one's own with its own settings; parts of another design, linked

**[Mountain lake for the desk](src/document/base_feature/mountain.rs)** (`base_feature_mountain`). A small landscape on a wooden board. A few lines of code work out how high the ground is at every point of a grid and make a body of the triangles between them. The design takes that body in as it is, and the usual steps go on with it: a lake is cut by the ground, and a hole for a flag is drilled into the top.

- Shows: a body made by a program, put into the design
- Settings: Points along one side 12 to 48; Height of the mountains 25 to 60 mm; Height of the water 9 to 16 mm; Direction of the ridge 0 to 90 deg
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::surface::sew`

**[Twisted vase with waves](src/document/base_feature/wave_vase.rs)** (`base_feature_wave_vase`). The skin of this vase exists only as a formula: a radius for every angle and height, with waves that wind around it. The program works out rings of points and closes them to a body. A second, smaller body from the same formula is the hollow; the foot is an ordinary round plate that is joined to it.

- Shows: a body made by a program, put into the design
- Settings: Waves around it 3 to 12; Depth of the waves 0.5 to 5 mm; Twist from bottom to top 0 to 180 deg; Height 70 to 140 mm; Wall 2 to 5 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::surface::sew`

**[Tray for a found stone](src/document/base_feature/carved_tray.rs)** (`base_feature_carved_tray`). Somebody measured a stone: seven rings around it, twelve distances in each. A program draws smooth curves through these numbers and makes a body of them. In the design this body is a cutter first, a little larger than the stone, and then the stone itself, which lies in its own hollow.

- Shows: a body made by a program, put into the design
- Settings: Play around the stone 0.5 to 3 mm; How deep it lies, as a share of its height 0.2 to 0.5; Distance between stone and tray 0 to 50 mm; Points between two measured ones 1 to 5
- Calls: `echoes_kernel::cut` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::scale` `echoes_kernel::surface::sew`

**[Circuit board with coolers from a step of our own](src/document/base_feature/cooled_board.rs)** (`base_feature_cooled_board`). No kernel has a step that makes a cooler. This design brings one along: a name, seven settings with units, limits and defaults, and a function. The board uses it three times, between ordinary blocks and rods. It stands in the list of steps like any other, and is built again when a formula changes one of its settings.

- Shows: a step of one's own with its own settings
- Settings: Fins of the large cooler 6 to 16; Height of the large cooler 12 to 40 mm; Thickness of a fin 1 to 1.5 mm; Capacitors 2 to 5
- Calls: `echoes_kernel::measure`

**[Hand cart with linked wheels](src/document/base_feature/linked_wheels.rs)** (`base_feature_linked_wheels`). Three designs that lie in three files. The hub is one; the wheel takes the hub out of its file; the cart takes tyre, rim and hub, and the radius of the wheel as a value. Then the wheel gets a new version. The cart is told of it and stays as it was, until the link is updated: then its axles, its tray and its handle go up with the larger wheels.

- Shows: parts of another design, linked
- Settings: Diameter of the new wheel 150 to 240 mm; Holes in the new rim 3 to 8; Take the new version on or off
- Calls: `echoes_kernel::measure` `echoes_kernel::moved`

### Take a body out of the design (`remove`)

Takes a body or a whole component out of the design from this step on. The steps before it keep it, so what was made with its help stays as it is.

- Built: body or component

**[Stone bridge and its wooden frame](src/document/remove/arch_bridge.rs)** (`remove_arch_bridge`). Stones of an arch do not hold before the last one is in, so masons lay them on a wooden frame. The design works in the same order: frame, stones, road. Then one step takes the frame out, and nothing else changes, because the stones have already got their shape.

- Shows: body or component
- Settings: Stones in the arch 7 to 21; Width of the opening 80 to 160 mm; Width of the road 30 to 70 mm; Frame taken out on or off
- Calls: `echoes_kernel::cut` `echoes_kernel::measure`

**[Case around a battery and a board](src/document/remove/case_dummies.rs)** (`remove_case_dummies`). The battery and the circuit board of this case are bought, not made. Simple stand-ins of the right size give the case its measures and prove that nothing touches. Then they are taken out, so that a file for the printer holds only what is to be printed.

- Shows: body or component
- Settings: Length of the battery 35 to 70 mm; Room around the parts 0.5 to 3 mm; Wall 1.5 to 4 mm; Battery and board taken out on or off
- Calls: `echoes_kernel::common` `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure`

**[Table bell from a mould with a core](src/document/remove/bell_casting.rs)** (`remove_bell_casting`). Bronze runs into the room between a mould of two halves and a core of clay. The design makes the three helpers first and gets the bell as the room that they leave. After that the step takes them out one after another, as in the foundry: first the halves, then the core.

- Shows: body or component
- Settings: How far (Bell alone, Everything still there, Front half taken out, Core still inside); Height of the bell 22 to 40 mm; Radius of the rim 15 to 23 mm; Thickness of the bronze 1.5 to 3 mm
- Calls: `echoes_kernel::cut` `echoes_kernel::join` `echoes_kernel::measure` `echoes_kernel::moved` `echoes_kernel::solid::revolve`
