//! Ball grids of the registrations, each with the positions that its pattern leaves empty.
//!
//! The body, the grid, the pitch and `b` are those of a variation, seen from above with A1 at the
//! top left; a registration has several greatest heights, of which a usual one is given.

/// Patterns of a registration with the same balls.
pub(super) struct Registration {
    pub standard: &'static str,
    /// Pitch between columns and between rows.
    pub pitch: [f64; 2],
    /// Diameter of a ball and its tolerance.
    pub ball: [f64; 2],
    /// Greatest height.
    pub high: f64,
    pub patterns: &'static [Layout],
}

/// Columns and rows, the bodies it comes in, across the columns and along them, and the positions
/// without a ball, separated by spaces.
pub(super) type Layout = ([usize; 2], &'static [[f64; 2]], &'static str);

pub(super) const PATTERNS: &[Registration] = &[
    Registration {
        standard: "JEDEC MO-210 (height typical)",
        pitch: [0.8, 0.8],
        ball: [0.45, 0.075],
        high: 1.2,
        patterns: &[
            (
                [6, 8],
                &[[6.0, 8.0], [6.0, 9.0], [8.0, 9.0], [7.0, 12.0]],
                "",
            ),
            (
                [9, 11],
                &[
                    [8.0, 10.0],
                    [10.0, 10.0],
                    [8.0, 11.5],
                    [8.0, 12.0],
                    [8.0, 14.0],
                    [11.5, 14.0],
                ],
                P60_9X11,
            ),
            ([9, 13], &[[9.0, 11.0]], P78_9X13),
            (
                [9, 15],
                &[
                    [8.0, 12.5],
                    [10.0, 12.5],
                    [8.0, 14.0],
                    [11.5, 14.0],
                    [10.0, 16.5],
                ],
                P84_9X15,
            ),
            ([9, 15], &[[8.0, 13.0]], P90_9X15),
            ([10, 12], &[[10.5, 13.0]], P63_10X12),
            ([8, 15], &[[11.0, 13.0], [8.0, 16.0]], P60_8X15),
            ([9, 15], &[[11.0, 13.0]], P90_9X15),
            ([12, 12], &[[11.0, 13.0]], P128_12X12),
            ([12, 16], &[[10.5, 13.5]], P126_12X16),
            ([8, 12], &[[8.0, 14.0]], P64_8X12),
            ([9, 16], &[[9.0, 14.0]], P96_9X16),
            ([12, 17], &[[10.0, 14.0]], P136_12X17),
            ([11, 17], &[[10.0, 14.0]], P144_11X17),
            ([11, 17], &[[10.5, 14.0], [11.0, 14.0]], P144_11X17),
            ([9, 11], &[[11.5, 14.0]], P56_9X11),
            ([13, 13], &[[13.0, 15.0]], P144_13X13),
            ([13, 15], &[[13.0, 15.0]], ""),
            ([13, 17], &[[13.0, 15.0]], ""),
            ([7, 15], &[[9.0, 16.0]], P60_7X15),
            ([9, 15], &[[9.0, 16.0]], P64_9X15),
            ([9, 15], &[[9.0, 16.0]], P80_9X15),
            ([9, 19], &[[10.0, 16.5]], P68_9X19),
            ([14, 22], &[[12.0, 18.0]], P252_14X22),
            ([16, 22], &[[14.0, 18.0]], P272_16X22),
            ([16, 22], &[[14.0, 18.0]], P316_16X22),
        ],
    },
    Registration {
        standard: "JEDEC MO-210 (height typical)",
        pitch: [0.8, 0.8],
        ball: [0.475, 0.075],
        high: 1.2,
        patterns: &[
            ([9, 13], &[[7.5, 11.0], [8.0, 11.0], [10.0, 11.0]], P78_9X13),
            (
                [9, 17],
                &[[7.5, 14.0], [8.0, 14.0], [9.0, 14.0], [10.0, 14.0]],
                P102_9X17,
            ),
            ([11, 13], &[[9.0, 11.0], [10.0, 11.0]], P82_11X13),
            ([11, 17], &[[9.0, 14.0], [10.0, 14.0]], P106_11X17),
            ([9, 16], &[[10.0, 13.0]], P96_9X16),
        ],
    },
    Registration {
        standard: "JEDEC MO-210 (height typical)",
        pitch: [0.8, 0.8],
        ball: [0.5, 0.075],
        high: 1.2,
        patterns: &[
            ([9, 10], &[[11.5, 10.0]], P60_9X10),
            ([10, 13], &[[9.0, 11.0]], P78_10X13),
        ],
    },
    Registration {
        standard: "JEDEC MO-210 (height typical)",
        pitch: [0.8, 0.8],
        ball: [0.525, 0.075],
        high: 1.2,
        patterns: &[
            ([9, 16], &[[8.0, 14.0]], P96_9X16),
            ([11, 15], &[[10.0, 14.0], [10.0, 18.0]], P146_11X15),
            ([13, 15], &[[11.5, 13.5], [12.8, 13.5]], P154_13X15),
        ],
    },
    Registration {
        standard: "JEDEC MO-207 (typical)",
        pitch: [0.8, 0.8],
        ball: [0.45, 0.05],
        high: 1.2,
        patterns: &[
            ([9, 9], &[[8.0, 8.0], [8.0, 14.0]], P54_9X9),
            ([10, 15], &[[11.0, 14.0]], P137_10X15),
            ([14, 17], &[[12.0, 14.0]], P170_14X17),
        ],
    },
    Registration {
        standard: "JEDEC MO-207 (typical)",
        pitch: [0.75, 0.75],
        ball: [0.45, 0.05],
        high: 1.2,
        patterns: &[
            ([8, 11], &[[8.0, 14.0]], P60_8X11),
            ([8, 6], &[[8.0, 10.0]], ""),
            ([6, 13], &[[7.0, 11.5]], P52_6X13),
        ],
    },
    Registration {
        standard: "JEDEC MO-207 (typical)",
        pitch: [0.65, 0.65],
        ball: [0.4, 0.05],
        high: 1.2,
        patterns: &[([10, 17], &[[10.0, 11.5], [11.0, 11.5]], P134_10X17)],
    },
    Registration {
        standard: "JEDEC MO-207 (typical)",
        pitch: [0.5, 0.5],
        ball: [0.3, 0.05],
        high: 1.2,
        patterns: &[([17, 17], &[[12.0, 12.0]], P253_17X17)],
    },
    Registration {
        standard: "JEDEC MO-276 (height typical)",
        pitch: [0.5, 0.5],
        ball: [0.3, 0.075],
        high: 1.0,
        patterns: &[
            ([4, 11], &[[2.3, 5.8]], P35_4X11),
            ([5, 15], &[[2.73, 7.8]], P55_5X15),
            ([5, 14], &[[3.0, 7.5]], P53_5X14),
            ([5, 15], &[[3.0, 8.0]], P56_5X15),
            ([6, 15], &[[3.23, 7.8]], P78_6X15),
            ([9, 11], &[[6.0, 7.0]], P79_9X11),
            ([10, 14], &[[6.0, 8.0]], P56_10X14),
            ([11, 15], &[[6.0, 8.0]], P120_11X15),
            ([10, 22], &[[6.0, 12.0]], P180_10X22),
            ([11, 15], &[[7.0, 9.0]], P121_11X15),
            ([14, 16], &[[8.0, 9.5]], P149_14X16),
            ([16, 22], &[[9.0, 12.0]], P199_16X22),
            ([17, 17], &[[11.0, 11.5]], P253_17X17),
            ([14, 14], &[[11.0, 13.0], [11.5, 13.0]], P153_14X14),
            ([20, 20], &[[11.5, 13.0]], P209_20X20),
            ([14, 22], &[[11.5, 13.0]], P221_14X22),
            ([18, 24], &[[11.5, 13.0]], P254_18X24),
            ([20, 27], &[[12.0, 15.0]], P275_20X27),
            ([14, 28], &[[12.0, 16.0]], P132_14X28),
            (
                [14, 28],
                &[[12.0, 16.0], [12.0, 18.0], [14.0, 18.0]],
                P169_14X28,
            ),
            ([21, 29], &[[12.0, 16.0]], P346_21X29),
            ([26, 34], &[[16.0, 20.0]], P156_26X34),
            ([26, 34], &[[16.0, 20.0]], P193_26X34),
            ([26, 38], &[[17.0, 22.0]], P237_26X38),
        ],
    },
    Registration {
        standard: "JEDEC MO-276 (height typical)",
        pitch: [0.5, 0.5],
        ball: [0.325, 0.075],
        high: 1.0,
        patterns: &[
            ([14, 14], &[[7.5, 13.0], [9.0, 13.0]], P153_14X14),
            (
                [19, 24],
                &[[11.5, 13.0], [12.5, 14.0], [13.0, 14.0]],
                P297_19X24,
            ),
            ([19, 24], &[[11.5, 13.0]], P305_19X24),
            ([23, 26], &[[12.0, 14.0]], P460_23X26),
        ],
    },
    Registration {
        standard: "JEDEC MO-311 (height typical)",
        pitch: [0.8, 0.65],
        ball: [0.4, 0.075],
        high: 1.1,
        patterns: &[(
            [13, 17],
            &[[10.5, 11.5], [11.0, 11.5], [13.0, 13.5]],
            P178_13X17,
        )],
    },
    Registration {
        standard: "JEDEC MO-311 (height typical)",
        pitch: [0.8, 0.65],
        ball: [0.35, 0.075],
        high: 1.1,
        patterns: &[([12, 22], &[[10.0, 14.5]], P200_12X22)],
    },
    Registration {
        standard: "JEDEC MO-311 (height typical)",
        pitch: [0.8, 0.65],
        ball: [0.4, 0.075],
        high: 1.1,
        patterns: &[
            ([12, 22], &[[10.0, 15.0]], P200_12X22),
            ([12, 21], &[[10.0, 15.0]], P203_12X21),
            ([12, 10], &[[10.0, 7.5]], P100_12X10),
        ],
    },
    Registration {
        standard: "JEDEC MO-338 (height typical)",
        pitch: [0.8, 0.7],
        ball: [0.45, 0.05],
        high: 1.1,
        patterns: &[([15, 21], &[[12.4, 15.0]], "")],
    },
    Registration {
        standard: "JEDEC MO-328 (height typical)",
        pitch: [0.75, 0.75],
        ball: [0.45, 0.075],
        high: 1.2,
        patterns: &[([14, 18], &[[12.0, 14.0]], P180_14X18)],
    },
    Registration {
        standard: "JEDEC MO-336 (height typical)",
        pitch: [0.7, 0.7],
        ball: [0.45, 0.05],
        high: 1.1,
        patterns: &[([21, 21], &[[15.0, 15.0]], "")],
    },
    Registration {
        standard: "JEDEC MO-342 (height typical)",
        pitch: [0.65, 0.65],
        ball: [0.4, 0.075],
        high: 1.1,
        patterns: &[([21, 21], &[[14.0, 14.0]], "")],
    },
    Registration {
        standard: "JEDEC MO-344 (height typical)",
        pitch: [0.4, 0.4],
        ball: [0.25, 0.075],
        high: 1.0,
        patterns: &[
            ([28, 27], &[[14.0, 12.4]], P496_28X27),
            ([19, 30], &[[8.0, 13.0]], P210_19X30),
        ],
    },
    Registration {
        standard: "JEDEC MO-352 (height typical)",
        pitch: [0.4, 0.4],
        ball: [0.275, 0.05],
        high: 1.0,
        patterns: &[
            ([19, 30], &[[8.0, 12.4]], P561_19X30),
            ([19, 34], &[[8.0, 14.0]], ""),
            ([30, 34], &[[12.4, 14.0]], P1013_30X34),
        ],
    },
    Registration {
        standard: "JEDEC MO-350 (height typical)",
        pitch: [0.35, 0.4],
        ball: [0.2, 0.05],
        high: 1.0,
        patterns: &[([19, 30], &[[7.0, 12.4]], P563_19X30)],
    },
    Registration {
        standard: "JEDEC MO-360 (height typical)",
        pitch: [0.5, 0.7],
        ball: [0.3, 0.075],
        high: 1.0,
        patterns: &[([11, 13], &[[5.55, 9.0]], P113_11X13)],
    },
    Registration {
        standard: "JEDEC MO-361 (height typical)",
        pitch: [0.6, 0.675],
        ball: [0.3, 0.075],
        high: 1.0,
        patterns: &[([14, 21], &[[8.7, 14.4]], P264_14X21)],
    },
    Registration {
        standard: "JEDEC MO-363 (height typical)",
        pitch: [0.6, 0.5],
        ball: [0.3, 0.075],
        high: 1.0,
        patterns: &[([13, 23], &[[8.2, 12.4]], P245_13X23)],
    },
    Registration {
        standard: "JEDEC MO-365 (height typical)",
        pitch: [0.35, 0.35],
        ball: [0.15, 0.05],
        high: 1.0,
        patterns: &[([21, 25], &[[8.0, 9.5]], P201_21X25)],
    },
    Registration {
        standard: "JEDEC MO-365 (height typical)",
        pitch: [0.35, 0.35],
        ball: [0.2, 0.05],
        high: 1.0,
        patterns: &[([19, 37], &[[7.0, 14.0]], P518_19X37)],
    },
    Registration {
        standard: "JEDEC MO-367 (height typical)",
        pitch: [0.35, 0.35],
        ball: [0.225, 0.05],
        high: 1.0,
        patterns: &[([39, 39], &[[14.0, 14.0]], P1295_39X39)],
    },
    Registration {
        standard: "JEDEC MO-373 (height typical)",
        pitch: [0.4, 0.5],
        ball: [0.275, 0.05],
        high: 1.0,
        patterns: &[([16, 24], &[[7.0, 12.4]], P346_16X24)],
    },
    Registration {
        standard: "JEDEC MO-376 (height typical)",
        pitch: [0.75, 0.8],
        ball: [0.425, 0.075],
        high: 1.1,
        patterns: &[([13, 19], &[[10.9, 15.9]], P239_13X19)],
    },
    Registration {
        standard: "JEDEC MO-377 (height typical)",
        pitch: [0.7, 0.5],
        ball: [0.3, 0.05],
        high: 1.0,
        patterns: &[([11, 15], &[[7.6, 7.6]], P122_11X15)],
    },
    Registration {
        standard: "JEDEC MO-330 (height typical)",
        pitch: [0.6, 0.7],
        ball: [0.3, 0.05],
        high: 1.0,
        patterns: &[([14, 19], &[[8.7, 13.5]], P240_14X19)],
    },
    Registration {
        standard: "JEDEC MO-307 (height typical)",
        pitch: [0.5, 0.65],
        ball: [0.3, 0.05],
        high: 1.4,
        patterns: &[([15, 20], &[[8.0, 13.5]], P253_15X20)],
    },
    Registration {
        standard: "JEDEC MO-313 (height typical)",
        pitch: [0.5, 0.5],
        ball: [0.3, 0.05],
        high: 1.2,
        patterns: &[([27, 25], &[[15.0, 15.0]], P432_27X25)],
    },
    Registration {
        standard: "JEDEC MO-246 (height typical)",
        pitch: [0.65, 0.65],
        ball: [0.4, 0.075],
        high: 1.2,
        patterns: &[
            ([8, 22], &[[6.0, 15.0]], ""),
            ([11, 20], &[[8.0, 13.5]], P176_11X20),
            ([11, 13], &[[9.0, 12.0], [11.0, 13.0]], P108_11X13),
            ([13, 17], &[[9.0, 12.0], [11.0, 13.0]], P186_13X17),
            ([12, 18], &[[9.0, 13.0]], P160_12X18),
            ([12, 15], &[[10.0, 12.0], [11.0, 13.0]], P165_12X15),
            ([14, 19], &[[10.0, 14.0]], P190_14X19),
            ([16, 22], &[[12.0, 16.0]], P199_16X22),
        ],
    },
    Registration {
        standard: "JEDEC MO-246 (height typical)",
        pitch: [0.65, 0.65],
        ball: [0.45, 0.075],
        high: 1.2,
        patterns: &[
            ([16, 23], &[[11.5, 15.5]], P308_16X23),
            ([23, 29], &[[16.0, 19.5]], P666_23X29),
        ],
    },
    Registration {
        standard: "JEDEC MO-246 (height typical)",
        pitch: [0.65, 0.65],
        ball: [0.35, 0.075],
        high: 1.2,
        patterns: &[([12, 24], &[[8.05, 15.85]], "")],
    },
    Registration {
        standard: "JEDEC MO-301 (height typical)",
        pitch: [0.65, 0.65],
        ball: [0.4, 0.05],
        high: 2.1,
        patterns: &[([20, 38], &[[13.5, 25.2]], P588_20X38)],
    },
    Registration {
        standard: "JEDEC MO-261 (height typical)",
        pitch: [0.8, 0.8],
        ball: [0.5, 0.05],
        high: 2.45,
        patterns: &[([29, 23], &[[24.5, 19.5]], P655_29X23)],
    },
    Registration {
        standard: "JEDEC MO-304 (height typical)",
        pitch: [1.0, 1.0],
        ball: [0.5, 0.05],
        high: 1.4,
        patterns: &[
            ([13, 15], &[[14.0, 16.5]], P136_13X15),
            ([10, 17], &[[12.0, 18.0], [14.0, 18.0]], P100_10X17),
            ([11, 17], &[[12.0, 18.0]], P132_11X17),
            ([13, 17], &[[14.0, 18.0]], P152_13X17),
            ([10, 17], &[[12.0, 18.0]], ""),
        ],
    },
    Registration {
        standard: "JEDEC MO-234 (height typical)",
        pitch: [1.0, 1.0],
        ball: [0.4, 0.05],
        high: 1.4,
        patterns: &[([4, 6], &[[6.0, 8.0]], "")],
    },
    Registration {
        standard: "JEDEC MO-234 (height typical)",
        pitch: [1.0, 1.0],
        ball: [0.45, 0.05],
        high: 1.4,
        patterns: &[
            ([8, 8], &[[10.0, 13.0]], ""),
            ([8, 10], &[[10.0, 13.0]], ""),
            ([11, 15], &[[13.0, 15.0]], ""),
            ([13, 15], &[[13.0, 15.0]], ""),
            ([10, 14], &[[15.0, 17.0]], ""),
        ],
    },
    Registration {
        standard: "JEDEC MO-234 (height typical)",
        pitch: [1.0, 1.0],
        ball: [0.5, 0.05],
        high: 1.4,
        patterns: &[
            ([8, 10], &[[10.0, 12.0]], ""),
            ([11, 15], &[[12.0, 16.0]], ""),
            ([12, 16], &[[13.0, 17.0]], ""),
        ],
    },
    Registration {
        standard: "JEDEC MO-234 (height typical)",
        pitch: [1.0, 1.0],
        ball: [0.4, 0.05],
        high: 1.4,
        patterns: &[([5, 5], &[[6.0, 8.0]], P666_23X29)],
    },
    Registration {
        standard: "JEDEC MO-285 (height typical)",
        pitch: [0.8, 0.8],
        ball: [0.45, 0.05],
        high: 1.0,
        patterns: &[([12, 16], &[[10.0, 13.5]], P148_12X16)],
    },
    Registration {
        standard: "JEDEC MO-285 (height typical)",
        pitch: [0.65, 0.65],
        ball: [0.4, 0.05],
        high: 1.0,
        patterns: &[
            ([6, 10], &[[4.5, 7.0]], ""),
            ([8, 13], &[[6.0, 9.0]], ""),
            ([4, 5], &[[3.0, 4.0]], ""),
        ],
    },
    Registration {
        standard: "JEDEC MO-285 (height typical)",
        pitch: [0.5, 0.5],
        ball: [0.3, 0.05],
        high: 1.0,
        patterns: &[
            ([5, 7], &[[3.0, 4.0]], ""),
            ([6, 6], &[[3.5, 4.0]], ""),
            ([6, 8], &[[4.0, 5.0]], ""),
        ],
    },
    Registration {
        standard: "JEDEC MO-284 (height typical)",
        pitch: [0.8, 1.0],
        ball: [0.45, 0.05],
        high: 1.2,
        patterns: &[
            ([9, 12], &[[8.0, 12.5], [8.0, 14.0], [10.0, 12.5]], P60_9X12),
            ([12, 18], &[[11.0, 18.5]], P144_12X18),
        ],
    },
    Registration {
        standard: "JEDEC MO-205 (height typical)",
        pitch: [0.8, 0.8],
        ball: [0.5, 0.05],
        high: 1.7,
        patterns: &[
            ([10, 14], &[[9.0, 13.0]], ""),
            ([9, 15], &[[9.0, 13.0]], ""),
            ([6, 16], &[[5.5, 13.5]], ""),
            ([10, 15], &[[9.0, 13.0]], ""),
            ([9, 14], &[[9.0, 13.0]], ""),
            ([6, 19], &[[5.5, 16.0]], ""),
            ([6, 9], &[[5.5, 8.0]], ""),
        ],
    },
    Registration {
        standard: "JEDEC MO-216 (height typical)",
        pitch: [0.8, 0.8],
        ball: [0.4, 0.05],
        high: 1.2,
        patterns: &[([12, 12], &[[10.0, 10.0]], P123_12X12)],
    },
    Registration {
        standard: "JEDEC MO-211 (height typical)",
        pitch: [0.5, 0.5],
        ball: [0.3, 0.05],
        high: 0.8,
        patterns: &[
            ([2, 3], &[[1.3, 1.8]], ""),
            ([3, 4], &[[1.8, 2.3]], ""),
            ([4, 5], &[[2.3, 2.8]], ""),
            ([5, 6], &[[2.8, 3.3]], ""),
            ([2, 4], &[[1.3, 2.3]], ""),
        ],
    },
    Registration {
        standard: "JEDEC MO-195 (height typical)",
        pitch: [0.5, 0.5],
        ball: [0.3, 0.05],
        high: 1.2,
        patterns: &[
            ([12, 18], &[[7.0, 10.0]], ""),
            ([16, 24], &[[9.0, 13.0]], ""),
            ([13, 19], &[[7.0, 10.0]], ""),
            ([17, 25], &[[9.0, 13.0]], ""),
        ],
    },
    Registration {
        standard: "JEDEC MS-028 (height typical)",
        pitch: [1.27, 1.27],
        ball: [0.75, 0.15],
        high: 2.4,
        patterns: &[
            ([9, 17], &[[14.0, 22.0]], ""),
            ([11, 19], &[[21.0, 25.0]], ""),
        ],
    },
    Registration {
        standard: "JEDEC MS-028 (height typical)",
        pitch: [1.0, 1.0],
        ball: [0.6, 0.1],
        high: 2.2,
        patterns: &[
            ([7, 17], &[[11.0, 18.0]], ""),
            ([9, 17], &[[11.0, 18.0]], ""),
            ([11, 19], &[[14.0, 22.0]], ""),
        ],
    },
];

const P60_9X11: &str = "A4:L6 F1 G9 H1 J9 K1 L9";
const P78_9X13: &str = "A4:N6";
const P84_9X15: &str = "A4:R6 K1 L9 M1 N9 P1 R9";
const P90_9X15: &str = "A4:R6";
const P63_10X12: &str = "A3:B8 B2:C2 C1:K2 C9:K10 L3:M8";
const P60_8X15: &str = "A3:R6";
const P128_12X12: &str = "E5:H8";
const P126_12X16: &str = "A5:T8 K1 K12";
const P64_8X12: &str = "A3:B6 C1:K1 C8:K8 L3:M6";
const P96_9X16: &str = "A4:T6";
const P136_12X17: &str = "A5:U8";
const P144_11X17: &str = "A6:U6 C5:R7";
const P56_9X11: &str = "A4:L6 F1:K1 F9:J9 L9";
const P144_13X13: &str = "E5:J9";
const P60_7X15: &str = "A3:R5";
const P64_9X15: &str = "A1 A4:R6 B9:C9 C1 E1:F1 E9:F9 M1:N9 P2:P8 R3:R7";
const P80_9X15: &str = "A4:R6 K1:P1 K9:N9 R9";
const P68_9X19: &str = "A3:A7 A4:W6 B1:D9 K1 L9 M1 N9 P1 R9 T1:V9 W3:W7";
const P252_14X22: &str = "A4:A11 A7:AB8 AB4:AB11";
const P272_16X22: &str = "A5:A12 A8:AB9 F1:U1 F16:U16 AB5:AB12";
const P316_16X22: &str = "C8:Y9";
const P102_9X17: &str = "A4:U6";
const P82_11X13: &str = "A5:N7 B1:M1 B11:M11";
const P106_11X17: &str = "A5:U7 B1:T1 B11:T11";
const P60_9X10: &str = "A4:K6";
const P78_10X13: &str = "A4:N7";
const P146_11X15: &str = "A5:A7 A6:R6 R5:R7";
const P154_13X15: &str = "A4:B10 H1:H13 P4:R10";
const P54_9X9: &str = "A4:J6";
const P137_10X15: &str = "A1 A3:A8 R3:R8";
const P170_14X17: &str = "A6:U9";
const P60_8X11: &str = "A2:B7 B1:B8 K1:K8 K2:L7";
const P52_6X13: &str = "A3:N4";
const P134_10X17: &str = "A3:A8 A4:U4 H7:H10 J10 K7:K10 U3:U8";
const P253_17X17: &str = "F6:L11";
const P35_4X11: &str = "B2:B3 D3 E2 F3 G2 H3 J2 K3";
const P55_5X15: &str = "B3 C2 C4 D3 E2 E4 F3 G2 G4 H3 J2 J4 K3 L2 L4 M3 N2 N4 P3:R3";
const P53_5X14: &str = "A3 C3 D2 D4 E3 F2 F4 G3 H2 H4 J3 K2 K4 L3 M2 M4 N3";
const P56_5X15: &str = "A3 C3 D2 D4 E3 F2 F4 G3 H2 H4 J3 K2 K4 L3 M2 M4 N3 P2 P4";
const P78_6X15: &str = "C3 E3 F4 G1 G3 G6 H4 J3 J6 K4 L3 N3";
const P79_9X11: &str = "C3:J3 C4:C7 C7:J7 J4:J7";
const P56_10X14: &str = "A2:B9 B1:N2 B9:N10 E3:F3 E8:F10 J3:K3 J8:K10 N3:P9 P2:P9";
const P120_11X15: &str = "D4:M8";
const P180_10X22: &str = "C7:D10 E4:W4 L7:L10 M10 N7:N10 Y6:Y10 Y7:AA9";
const P121_11X15: &str = "C4:N4 C8:N8 D3:D9 D5:E8 F3:F4 F9 H3:H4 H9 K3:K4 K9 L5:M8 M3:M9";
const P149_14X16: &str = "A3:A12 A8:T9 E1:E4 G10:T10 K1:L10 T3:T12";
const P199_16X22: &str = "A1 A4:A13 D1:J1 D16:J16 E6:V11 F5:U12 P1:W1 P16:W16 AB4:AB13";
const P153_14X14: &str = "D5:D11 D11:L11 E4:L4 F6:J9 L5:L11";
const P209_20X20: &str = "A5 A7 A9 A12 A14 A16 B3:C18 C2:V3 C19 D18:V19 E1:E3 E20 G1:G3 G8:G14 G14:P14 G20 H7:P7 \
    J1:J3 J9:M12 J20 M1:M3 M20 P1:P3 P8:P14 P20 T1:T3 T20 V3:W18 Y5 Y7 Y9 Y12 Y14 Y16";
const P221_14X22: &str = "C1:Y1 C14:Y14 D9:E14 E2:E14 E6:AB7";
const P254_18X24: &str = "A10:AD11 A12:K12 B2:J2 B17:H17 C1:AB1 C18:AB18 E2:F12 L2:L6 M2:N2 P2:P6 R12:AD12 T2:AC2 \
    U17:AC17 W2:Y12";
const P275_20X27: &str = "A10:AG14 B2:AF2 B19:AF19 C1:AE2 C19:AE20 E3:F14 L3:L5 U3:U5 AB3:AC14";
const P132_14X28: &str = "A1:A3 A5 A7:A8 A10 A12:A14 B1 B3:G12 B14 C1:C14 D2:D13 E1:G14 K3:L12 M3:U4 M11:U12 N6:T9 \
    V3:W12 AB1:AD14 AB2:AF13 AF1:AH1 AF14:AH14 AG3:AG12 AH2:AH3 AH5 AH7:AH8 AH10 AH12:AH14";
const P169_14X28: &str = "A1:A3 A5 A7:A8 A10 A12:A14 B1 B3:G12 B14 C1:C14 D2:D13 E1:G14 L5:L11 L11:V11 M4:V4 N6:T9 \
    V5:V11 AB1:AD14 AB2:AF13 AF1:AH1 AF14:AH14 AG3:AG12 AH2:AH3 AH5 AH7:AH8 AH10 AH12:AH14";
const P346_21X29: &str = "A1:A3 A2:AJ2 A5:A6 A8:A10 A12:A14 A16:A17 A19:A21 A20:AJ20 B1:B21 D1:AF2 D20:AF21 G5 G8:G9 \
    G13:G14 G17 H1:K21 T8:AA13 AH1:AH21 AJ1:AJ3 AJ5:AJ6 AJ8:AJ10 AJ12:AJ14 AJ16:AJ17 AJ19:AJ21";
const P156_26X34: &str = "A2:AP2 A4:AP4 A6:C21 A23:AP23 A25:AP25 B1:B26 B4:AN6 B22:AN23 D1:D9 D11 D13:D14 D16 \
    D18:D26 D21:AL25 E3:E7 E9:K18 E20:E25 F1:AJ6 F7:F26 F21:AJ26 G8:G19 H7:K26 N9:P18 R9:Y10 \
    R17:Y18 T12:W15 AA9:AB18 AE7:AG26 AE8:AJ19 AJ7:AK7 AJ20:AK25 AK3:AK7 AK9:AK18 AL1:AL9 AL11 \
    AL13:AL14 AL16 AL18:AL26 AM6:AP21 AN1:AN26";
const P193_26X34: &str = "A2:AP2 A4:AP4 A6:C21 A23:AP23 A25:AP25 B1:B26 B4:AN6 B22:AN23 D1:D9 D11 D13:D14 D16 \
    D18:D26 D21:AL25 E3:E7 E9:K18 E20:E25 F1:AJ6 F7:F26 F21:AJ26 G8:G19 H7:K26 P11:P17 \
    P17:AA17 R10:AA10 T12:W15 AA11:AA17 AE7:AG26 AE8:AJ19 AJ7:AK7 AJ20:AK25 AK3:AK7 AK9:AK18 \
    AL1:AL9 AL11 AL13:AL14 AL16 AL18:AL26 AM6:AP21 AN1:AN26";
const P237_26X38: &str = "A1:A5 A7:A8 A10:A11 A13:A14 A16:A17 A19:A20 A22:A26 B1:C2 B4:B23 B9:M18 B25:C26 C2:J25 \
    E1:AP3 E26:J26 K24:AP26 M6:M21 N6:AF6 N21:AF21 R4:AD6 R21:AD26 T11:T17 T17:AC17 U10:AC10 \
    V12:AA15 AC11:AC17 AG6:AG21 AG9:AU18 AK2:AT25 AT1:AU2 AT26:AU26 AU4:AU23 AU25:AU26 AV1:AV5 \
    AV7:AV8 AV10:AV11 AV13:AV14 AV16:AV17 AV19:AV20 AV22:AV26";
const P297_19X24: &str = "A11:AD12 A13:F13 C1:AB1 C2:D2 C19:AB19 F2:G7 F8:F13 J2:K2 L13:P13 M1:N13 R2:T2 V2:W7 \
    W8:W12 Y13:AD13 AA2:AB2";
const P305_19X24: &str = "A11:AD12 A13:F13 C1:AB1 C2:D2 C19:E19 F2:G7 F8:F13 H19 J2:K2 L13:P13 M1:N13 R2:T2 R19:AB19 \
    V2:W7 W8:W12 Y13:AD13 AA2:AB2";
const P460_23X26: &str = "L1:T23";
const P178_13X17: &str = "A7:U7 C1:R1 C13:R13";
const P200_12X22: &str = "A6:AB7 L1:M12";
const P203_12X21: &str = "A8:AA8 E1:F8 U1:V8";
const P100_12X10: &str = "A6:K7";
const P180_14X18: &str = "A6:V9";
const P496_28X27: &str = "H5:Y24";
const P210_19X30: &str = "D3:AG17";
const P561_19X30: &str = "A1 R3:T6";
const P1013_30X34: &str = "A1 B15:D16";
const P563_19X30: &str = "A1 R3:T5";
const P113_11X13: &str = "C5:C7 D4:F4 D5 D7:D8 D8:F8 E2:E4 E9:E10 F6 G5 G7 J4:K5 J7:K8 K5:L7";
const P264_14X21: &str =
    "D5:D6 D9:D10 G1 G5:G6 G9:G10 G14 K5:K6 K9:K10 N5:N6 N9:N10 T1 T4:T6 T9:T11 T14 V6 V9 W7:W8";
const P245_13X23: &str = "D8:E8 E13 F1:G8 H1:H2 K1 M1:M10 P1 T1:T2 U1:V8 W8:Y8 W13";
const P201_21X25: &str = "C3 D3:AB19";
const P518_19X37: &str = "A1 G1:J1 G19:J19 H1:H19 J3 J5 J7 J9 J11 J13 J15 J17 K1:K19 T1:AB1 T19:AB19 U1:U8 U12:U19 \
    V1:V19 W3 W5 W7 W9 W11 W13 W15 W17 Y1:Y19 AA1:AA8 AA12:AA19 AH1:AH19 AJ1:AL1 AJ3 AJ5 AJ7 \
    AJ9 AJ11 AJ13 AJ15 AJ17 AJ19:AL19 AK1:AK19";
const P1295_39X39: &str = "L11 N13:AG27";
const P346_16X24: &str = "D1 F1 H1 K1 M1:N15 R1 U1 W1 AA1";
const P239_13X19: &str = "A6:B6 A8:B8 V6:W6 V8:W8";
const P122_11X15: &str = "B4:P4 B6:C6 B8:P8 E5:F8 H5:H8 K6 L5:L8 N6:P6";
const P240_14X19: &str =
    "D7:D8 F5:F6 F9:F10 G2 G13 K2:L2 K13:L13 N5:N6 N9:N10 P1 P3:P4 P11:P12 P14 T6 T9 U7:U8";
const P253_15X20: &str = "B6 B10 C5 C11 D6 D10 E5 E7 E9 E11 F6 F10 G5 G11 H6 H10 J5 J11 K6 K10 L5 L11 M6 M10 N5 N7 \
    N9 N11 P4:V4 P6:V6 P8 P10 P12 R9 T10:V10 U12:V12";
const P432_27X25: &str = "A7:AE7 A14:AE14 A21:AE21 K1:T27";
const P176_11X20: &str = "B3:B9 B4:T4 B8:T8 T3:T9 U3:V3 U9:V9";
const P108_11X13: &str = "A1 D5:D8 E4:K8";
const P186_13X17: &str = "A1 F6:F9 G5:M9";
const P160_12X18: &str = "C3:T3 C4:C10 C10:T10 F6:N7 T4:T10";
const P165_12X15: &str = "A1 A12 F5:F7 F6:K7 R1 R12";
const P190_14X19: &str = "A6:W9";
const P308_16X23: &str = "A8:AC9 J1:R1 J16:R16";
const P666_23X29: &str = "A1";
const P588_20X38: &str = "A1:A2 A19:A20 B1 B20 G3:L18 AH3:AM18 AU1:AV1 AU20:AV20 AV2 AV19:AV20";
const P655_29X23: &str = "A1:A2 A28:A29 B1 B29 AB1:AC1 AB29:AC29 AC2 AC28:AC29";
const P136_13X15: &str = "A5:B9 A7:R7 E1:L2 E12:L13 P5:R9";
const P100_10X17: &str = "A3:C8 B2:C9 C1:R1 C10:R10 R2:T9 R3:U8";
const P132_11X17: &str = "A4:C8 A6:U6 F1:M1 F11:M11 R4:U8";
const P152_13X17: &str = "A5:C9 A7:U7 F1:M2 F12:M13 R5:U9";
const P148_12X16: &str = "A4:B9 D1:N1 D12:N12 R4:T9";
const P60_9X12: &str = "A4:M6 G1:M1 G9:M9";
const P144_12X18: &str = "A5:V8";
const P123_12X12: &str = "A1 A3:A5 A8:A10 E6:H7 M3:M5 M8:M10";
