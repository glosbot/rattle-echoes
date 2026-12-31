// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The kinds of dimensions and tolerances and the rules for them, with the words by which a STEP file names them
//! (ISO 10303-242 and ISO 10303-47).

/// Makes a list of kinds whose words in a file are looked up in both directions.
macro_rules! words {
    ($(#[$about:meta])* $name:ident { $($(#[$one:meta])* $kind:ident = $word:literal,)* }) => {
        $(#[$about])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
        pub enum $name { $($(#[$one])* $kind,)* }

        impl $name {
            /// All of them, in the order of the list.
            pub const ALL: &[$name] = &[$($name::$kind,)*];

            /// The word in a file.
            pub fn word(self) -> &'static str {
                match self { $($name::$kind => $word,)* }
            }

            /// The one with this word.
            pub fn of(word: &str) -> Option<$name> {
                match word { $($word => Some($name::$kind),)* _ => None }
            }
        }
    };
}

words! {
    /// What a dimension measures. Angles are in radians, everything else is in millimetres.
    DimensionKind {
        /// The diameter of a hole, a shaft or a disc.
        Diameter = "diameter",
        /// The radius of a round.
        Radius = "radius",
        /// The diameter of a ball.
        SphericalDiameter = "spherical diameter",
        /// The radius of a ball.
        SphericalRadius = "spherical radius",
        /// The width between two parallel faces, a size (ISO 14405).
        Thickness = "thickness",
        /// The length along a curve.
        CurveLength = "curve length",
        /// The diameter of the tube of a ring.
        MinorDiameter = "toroidal minor diameter",
        /// The diameter of the middle line of a ring.
        MajorDiameter = "toroidal major diameter",
        /// The radius of the tube of a ring.
        MinorRadius = "toroidal minor radius",
        /// The radius of the middle line of a ring.
        MajorRadius = "toroidal major radius",
        /// The outer diameter of a ring.
        HighDiameter = "toroidal high major diameter",
        /// The inner diameter of a ring.
        LowDiameter = "toroidal low major diameter",
        /// The outer radius of a ring.
        HighRadius = "toroidal high major radius",
        /// The inner radius of a ring.
        LowRadius = "toroidal low major radius",
        /// The angle of a cone or between the sides of a wedge.
        AngularSize = "angular size",
        /// A straight distance.
        Distance = "linear distance",
        /// From the middle of the first to the outer side of the second.
        CentreToOuter = "linear distance centre outer",
        /// From the middle of the first to the inner side of the second.
        CentreToInner = "linear distance centre inner",
        /// From the outer side of the first to the middle of the second.
        OuterToCentre = "linear distance outer centre",
        /// From the outer side of the first to the outer side of the second.
        OuterToOuter = "linear distance outer outer",
        /// From the outer side of the first to the inner side of the second.
        OuterToInner = "linear distance outer inner",
        /// From the inner side of the first to the middle of the second.
        InnerToCentre = "linear distance inner centre",
        /// From the inner side of the first to the outer side of the second.
        InnerToOuter = "linear distance inner outer",
        /// From the inner side of the first to the inner side of the second.
        InnerToInner = "linear distance inner inner",
        /// A distance along a curve.
        CurvedDistance = "curved distance",
        /// The angle between two things.
        Angle = "angular location",
    }
}

impl DimensionKind {
    /// Whether it runs from one thing to another; the others are sizes of one thing.
    pub fn is_distance(self) -> bool {
        self >= DimensionKind::Distance
    }

    /// Whether its value is an angle, in radians.
    pub fn is_angle(self) -> bool {
        matches!(self, DimensionKind::AngularSize | DimensionKind::Angle)
    }
}

words! {
    /// Rules for a dimension (ISO 14405).
    SizeModifier {
        /// A radius that may have no flats and no reversals.
        ControlledRadius = "controlled radius",
        /// The side of a square.
        Square = "square",
        /// Holds for the statistics of many parts.
        Statistical = "statistical",
        /// Several pieces count as one (CF).
        ContinuousFeature = "continuous feature",
        /// Between two opposite points (LP).
        TwoPoint = "two point size",
        /// Of the largest ball that fits there (LS).
        LocalBall = "local size defined by a sphere",
        /// By the least squares (GG).
        LeastSquares = "least squares association criteria",
        /// Of the largest perfect shape inside (GX).
        MaximumInscribed = "maximum inscribed association criteria",
        /// Of the smallest perfect shape around (GN).
        MinimumCircumscribed = "minimum circumscribed association criteria",
        /// Of the circle with the same length around (CC).
        ByCircumference = "circumference diameter calculated size",
        /// Of the circle with the same area (CA).
        ByArea = "area diameter calculated size",
        /// Of the cylinder with the same volume (CV).
        ByVolume = "volume diameter calculated size",
        /// The largest of the sizes there (SX).
        LargestRank = "maximum rank order size",
        /// The smallest of the sizes there (SN).
        SmallestRank = "minimum rank order size",
        /// The mean of the sizes there (SA).
        MeanRank = "average rank order size",
        /// The median of the sizes there (SM).
        MedianRank = "median rank order size",
        /// The middle between the largest and the smallest size there (SD).
        MiddleRank = "mid range rank order size",
        /// The largest less the smallest size there (SR).
        RangeRank = "range rank order size",
        /// In any part of the length.
        AnyPart = "any part of the feature",
        /// In any cross section (ACS).
        AnySection = "any cross section",
        /// In one given cross section (SCS).
        GivenSection = "specific fixed cross section",
        /// Several alike have it together (CT).
        CommonTolerance = "common tolerance",
        /// A perfect envelope at the largest material size (E).
        Envelope = "envelope requirement",
        /// The size alone counts, without an envelope.
        Independent = "independency",
        /// Measured without a force on the part (F).
        FreeState = "free state condition",
    }
}

words! {
    /// Which property a tolerance limits (ISO 1101). The words are those of the records.
    ToleranceKind {
        /// The angle to a datum.
        Angularity = "ANGULARITY_TOLERANCE",
        /// The run-out of one circle around a datum axis.
        CircularRunout = "CIRCULAR_RUNOUT_TOLERANCE",
        /// Roundness of every cross section.
        Roundness = "ROUNDNESS_TOLERANCE",
        /// The axis on a datum axis.
        Coaxiality = "COAXIALITY_TOLERANCE",
        /// The middle points on a datum axis.
        Concentricity = "CONCENTRICITY_TOLERANCE",
        /// Between two cylinders.
        Cylindricity = "CYLINDRICITY_TOLERANCE",
        /// Between two planes.
        Flatness = "FLATNESS_TOLERANCE",
        /// Parallel to a datum.
        Parallelism = "PARALLELISM_TOLERANCE",
        /// Square to a datum.
        Perpendicularity = "PERPENDICULARITY_TOLERANCE",
        /// The true place, measured from datums.
        Position = "POSITION_TOLERANCE",
        /// Every line of a face beside its ideal shape.
        LineProfile = "LINE_PROFILE_TOLERANCE",
        /// The whole face beside its ideal shape.
        SurfaceProfile = "SURFACE_PROFILE_TOLERANCE",
        /// Between two straight lines.
        Straightness = "STRAIGHTNESS_TOLERANCE",
        /// The middle plane on a datum plane.
        Symmetry = "SYMMETRY_TOLERANCE",
        /// The run-out of the whole face around a datum axis.
        TotalRunout = "TOTAL_RUNOUT_TOLERANCE",
    }
}

impl ToleranceKind {
    /// Whether it needs a datum. The four of form alone may have none, and those of profile and position may have some.
    pub fn needs_datum(self) -> bool {
        use ToleranceKind::*;
        !matches!(self, Roundness | Cylindricity | Flatness | Straightness | LineProfile | SurfaceProfile | Position)
    }
}

words! {
    /// Rules for the value of a tolerance.
    ToleranceModifier {
        /// The value counts at the largest material size and grows from there (M).
        MaximumMaterial = "maximum_material_requirement",
        /// The value counts at the least material size and grows from there (L).
        LeastMaterial = "least_material_requirement",
        /// What the tolerance does not use may go to the size (R).
        Reciprocity = "reciprocity_requirement",
        /// In any cross section (ACS).
        AnySection = "any_cross_section",
        /// One zone for all of the pieces (CZ).
        CommonZone = "common_zone",
        /// Each line of the face by itself (LE).
        LineElement = "line_element",
        /// Each line towards the axis by itself.
        EachRadialElement = "each_radial_element",
        /// Measured without a force on the part (F).
        FreeState = "free_state",
        /// The outer diameter of a thread (MD).
        MajorDiameter = "major_diameter",
        /// The inner diameter of a thread (LD).
        MinorDiameter = "minor_diameter",
        /// The pitch diameter of a thread (PD).
        PitchDiameter = "pitch_diameter",
        /// May not be higher in the middle (NC).
        NotConvex = "not_convex",
        /// Each of the pieces by itself (SEP REQT).
        Separate = "separate_requirement",
        /// Holds for the statistics of many parts.
        Statistical = "statistical_tolerance",
        /// The plane that touches the face counts (T).
        TangentPlane = "tangent_plane",
    }
}

words! {
    /// Rules for a datum in one tolerance.
    DatumModifier {
        /// In any cross section (ACS).
        AnySection = "any_cross_section",
        /// Any longitudinal section (ALS).
        AnyLongitudinalSection = "any_longitudinal_section",
        /// The basic shape of a complex datum.
        Basic = "basic",
        /// Of the thing that touches it (CF).
        ContactingFeature = "contacting_feature",
        /// Only u and rotation are fixed.
        DegreeU = "degree_of_freedom_constraint_u",
        /// Only v and rotation are fixed.
        DegreeV = "degree_of_freedom_constraint_v",
        /// Only w and rotation are fixed.
        DegreeW = "degree_of_freedom_constraint_w",
        /// The move along x is fixed.
        DegreeX = "degree_of_freedom_constraint_x",
        /// The move along y is fixed.
        DegreeY = "degree_of_freedom_constraint_y",
        /// The move along z is fixed.
        DegreeZ = "degree_of_freedom_constraint_z",
        /// The distance may vary (DV).
        DistanceVariable = "distance_variable",
        /// Measured without a force on the part (F).
        FreeState = "free_state",
        /// At its least material size (L).
        LeastMaterial = "least_material_requirement",
        /// A line of it (LN).
        Line = "line",
        /// The outer diameter of a thread (MD).
        MajorDiameter = "major_diameter",
        /// At its largest material size (M).
        MaximumMaterial = "maximum_material_requirement",
        /// The inner diameter of a thread (LD).
        MinorDiameter = "minor_diameter",
        /// Only the direction counts (><).
        Orientation = "orientation",
        /// The pitch diameter of a thread (PD).
        PitchDiameter = "pitch_diameter",
        /// A plane of it (PL).
        Plane = "plane",
        /// A point of it (PT).
        Point = "point",
        /// The datum moves along with the part.
        Translation = "translation",
    }
}

/// The shape of the zone in which something has to lie.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Zone {
    /// Between two planes, lines or shells, as the kind of the tolerance has it.
    #[default]
    Width,
    /// Inside a cylinder or a circle of this diameter.
    Diameter,
    /// Inside a ball of this diameter.
    Sphere,
}

words! {
    /// A rule for a datum that comes with a number, such as the diameter of the pin that stands for it.
    ValuedModifier {
        /// A cylinder of this diameter.
        CircularOrCylindrical = "circular_or_cylindrical",
        /// A ball of this diameter.
        Spherical = "spherical",
        /// Shifted by this distance.
        Distance = "distance",
        /// Sticks out of the part this far.
        Projected = "projected",
    }
}

/// Which of the angles between two things is meant.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AngleSide {
    /// The file names neither.
    #[default]
    Equal,
    /// The one below half a turn.
    Small,
    /// The one above half a turn.
    Large,
}

/// The piece of a face for which a tolerance holds, where it is not the whole face. Lengths are in millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Unit {
    /// On every piece of a line of this length.
    Length(f64),
    /// On every square with this side.
    Square(f64),
    /// On every rectangle with these sides.
    Rectangle(f64, f64),
    /// On every disc of this diameter.
    Circle(f64),
}
