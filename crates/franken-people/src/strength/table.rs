//! Published strength tests. `strength.rs` turns them into torques for one person.
use crate::Sex;
use crate::muscle::Source;

/// Torque is `size` times weight and height, times what angle and speed leave of it. `shape` holds
/// the paper's C2 to C6: width in 1/rad and place in rad of the best angle, the speeds in rad/s at
/// which 75% and 50% are left, and the growth while the muscle is stretched.
#[derive(Clone, Copy, Debug)]
pub(super) struct Curve {
    pub(super) size: f64,
    pub(super) sd: f64,
    pub(super) shape: [f64; 5],
}

/// People of one sex and their mean age.
#[derive(Debug)]
pub(super) struct Group {
    pub(super) sex: Sex,
    pub(super) age: f64,
    pub(super) curves: [Curve; 6],
}

/// Mean and deviation at each speed and angle. `None` where most people could not move that fast.
pub(super) type Grid = [[Option<[f64; 2]>; 5]; 6];
/// Mean and deviation for girls and boys of 4 to 17.
pub(super) type Child = [[[f64; 2]; 14]; 2];

pub const SOURCES: &[Source] = &[
    Source {
        id: "anderson_2007",
        citation: "Anderson DE, Madigan ML, Nussbaum MA. Maximum voluntary joint torque as a function of joint angle and angular velocity: model development and application to the lower limb. J Biomech 2007;40(14):3105-3113, Table 3",
        url: "https://doi.org/10.1016/j.jbiomech.2007.03.022",
        sample: "34 active adults: 14 aged 18 to 25, 14 aged 55 to 65 and 6 over 65, half of them women",
    },
    Source {
        id: "frey_law_2012",
        citation: "Frey-Law LA, Laake A, Avin KG, Heitsman J, Marler T, Abdel-Malek K. Knee and elbow 3D strength surfaces: peak torque-angle-velocity relationships. J Appl Biomech 2012;28(6):726-737, Tables 4 and 5",
        url: "https://doi.org/10.1123/jab.28.6.726",
        sample: "30 men, 24.2 ± 5.1 years, 180 cm, 81.5 kg, and 24 women, 22.8 ± 4.2 years, 166 cm, 67.3 kg",
    },
    Source {
        id: "peleg_2025",
        citation: "Peleg S, Shemy E, Arnon M, Dvir Z, Gorce P. Isokinetic strength profile of the wrist muscles: a study of healthy women and men. J Funct Morphol Kinesiol 2025;10(4):377, Table 1",
        url: "https://doi.org/10.3390/jfmk10040377",
        sample: "20 men, 25.5 ± 2.3 years, and 20 women, 25.8 ± 2.9 years",
    },
    Source {
        id: "graves_1990",
        citation: "Graves JE, Pollock ML, Carpenter DM, Leggett SH, Jones A, MacMillan M, Fulton M. Quantitative assessment of full range-of-motion isometric lumbar extension strength. Spine 1990;15(4):289-294, abstract",
        url: "https://doi.org/10.1097/00007632-199004000-00008",
        sample: "56 men, 29.4 ± 10.7 years, and 80 women, 24.3 ± 9.1 years. The abstract gives no height or weight",
    },
    Source {
        id: "baillargeon_2024",
        citation: "Baillargeon EM, Seitz AL, Ludvig D, Nicolozakes CP, Deshmukh SD, Perreault EJ. Older age is associated with decreased overall shoulder strength but not direction-specific differences in the three-dimensional feasible torque space. J Electromyogr Kinesiol 2024;77:102889, Tables 1 and 2",
        url: "https://doi.org/10.1016/j.jelekin.2024.102889",
        sample: "39 adults from 19 to 86, 22 of them women, both sexes together",
    },
    Source {
        id: "hebert_2015",
        citation: "Hébert LJ, Maltais DB, Lepage C, Saulnier J, Crête M. Hand-held dynamometry isometric torque reference values for children and adolescents. Pediatr Phys Ther 2015;27(4):414-423, Table 4 and appendix",
        url: "https://doi.org/10.1097/PEP.0000000000000179",
        sample: "348 children, 13 of each sex at every age from 4 to 17",
    },
];

/// `anderson_2007`: hip extension and flexion, knee extension and flexion, plantar flexion and
/// dorsiflexion of one group.
pub(super) const LEGS: [Group; 6] = [
    Group {
        sex: Sex::Male,
        age: 19.6,
        curves: [
            Curve {
                size: 0.161,
                sd: 0.049,
                shape: [0.958, 0.932, 1.578, 3.19, 0.242],
            },
            Curve {
                size: 0.113,
                sd: 0.025,
                shape: [0.738, -0.214, 2.095, 4.267, 0.218],
            },
            Curve {
                size: 0.163,
                sd: 0.04,
                shape: [1.258, 1.133, 1.517, 3.952, 0.095],
            },
            Curve {
                size: 0.087,
                sd: 0.015,
                shape: [0.869, 0.522, 2.008, 5.233, 0.304],
            },
            Curve {
                size: 0.095,
                sd: 0.022,
                shape: [1.391, 0.408, 0.987, 3.558, 0.295],
            },
            Curve {
                size: 0.033,
                sd: 0.005,
                shape: [1.51, -0.187, 0.699, 1.94, 0.828],
            },
        ],
    },
    Group {
        sex: Sex::Female,
        age: 19.6,
        curves: [
            Curve {
                size: 0.181,
                sd: 0.047,
                shape: [0.697, 1.242, 1.567, 3.164, 0.164],
            },
            Curve {
                size: 0.127,
                sd: 0.033,
                shape: [0.65, -0.35, 2.136, 4.349, 0.156],
            },
            Curve {
                size: 0.159,
                sd: 0.028,
                shape: [1.187, 1.274, 1.393, 3.623, 0.173],
            },
            Curve {
                size: 0.08,
                sd: 0.015,
                shape: [0.873, 0.635, 1.698, 4.412, 0.175],
            },
            Curve {
                size: 0.104,
                sd: 0.034,
                shape: [1.399, 0.424, 0.862, 3.109, 0.189],
            },
            Curve {
                size: 0.027,
                sd: 0.006,
                shape: [1.079, -0.302, 0.864, 2.399, 0.771],
            },
        ],
    },
    Group {
        sex: Sex::Male,
        age: 61.3,
        curves: [
            Curve {
                size: 0.171,
                sd: 0.043,
                shape: [0.922, 1.176, 1.601, 3.236, 0.32],
            },
            Curve {
                size: 0.107,
                sd: 0.02,
                shape: [0.712, -0.192, 2.038, 4.145, 0.206],
            },
            Curve {
                size: 0.156,
                sd: 0.031,
                shape: [1.225, 1.173, 1.518, 3.954, 0.266],
            },
            Curve {
                size: 0.081,
                sd: 0.017,
                shape: [0.986, 0.523, 1.83, 4.777, 0.23],
            },
            Curve {
                size: 0.114,
                sd: 0.029,
                shape: [1.444, 0.551, 0.593, 2.128, 0.35],
            },
            Curve {
                size: 0.028,
                sd: 0.005,
                shape: [1.293, -0.284, 0.634, 1.759, 0.999],
            },
        ],
    },
    Group {
        sex: Sex::Female,
        age: 58.1,
        curves: [
            Curve {
                size: 0.14,
                sd: 0.032,
                shape: [0.83, 1.241, 1.444, 2.919, 0.317],
            },
            Curve {
                size: 0.091,
                sd: 0.016,
                shape: [0.812, -0.196, 2.145, 4.366, 0.186],
            },
            Curve {
                size: 0.128,
                sd: 0.016,
                shape: [1.286, 1.141, 1.332, 3.469, 0.233],
            },
            Curve {
                size: 0.06,
                sd: 0.015,
                shape: [0.967, 0.402, 1.693, 4.41, 0.349],
            },
            Curve {
                size: 0.093,
                sd: 0.026,
                shape: [1.504, 0.381, 0.86, 3.126, 0.349],
            },
            Curve {
                size: 0.024,
                sd: 0.002,
                shape: [1.308, -0.254, 0.596, 1.654, 1.006],
            },
        ],
    },
    Group {
        sex: Sex::Male,
        age: 71.7,
        curves: [
            Curve {
                size: 0.144,
                sd: 0.039,
                shape: [0.896, 1.125, 1.561, 3.152, 0.477],
            },
            Curve {
                size: 0.101,
                sd: 0.025,
                shape: [0.762, -0.269, 1.875, 3.819, 0.296],
            },
            Curve {
                size: 0.137,
                sd: 0.017,
                shape: [1.31, 1.067, 1.141, 3.152, 0.386],
            },
            Curve {
                size: 0.069,
                sd: 0.022,
                shape: [0.838, 0.437, 1.718, 4.476, 0.414],
            },
            Curve {
                size: 0.106,
                sd: 0.035,
                shape: [1.465, 0.498, 0.49, 1.767, 0.571],
            },
            Curve {
                size: 0.029,
                sd: 0.002,
                shape: [1.419, -0.174, 0.561, 1.558, 1.198],
            },
        ],
    },
    Group {
        sex: Sex::Female,
        age: 68.3,
        curves: [
            Curve {
                size: 0.138,
                sd: 0.003,
                shape: [0.707, 1.542, 1.613, 3.256, 0.36],
            },
            Curve {
                size: 0.081,
                sd: 0.008,
                shape: [0.625, -0.422, 2.084, 4.245, 0.196],
            },
            Curve {
                size: 0.124,
                sd: 0.018,
                shape: [1.347, 1.14, 1.066, 2.855, 0.464],
            },
            Curve {
                size: 0.06,
                sd: 0.005,
                shape: [0.897, 0.445, 1.121, 2.922, 0.389],
            },
            Curve {
                size: 0.13,
                sd: 0.013,
                shape: [1.305, 0.58, 0.448, 1.612, 0.393],
            },
            Curve {
                size: 0.023,
                sd: 0.003,
                shape: [1.221, -0.369, 0.424, 1.177, 1.459],
            },
        ],
    },
];

/// `frey_law_2012`: mean and deviation in N m for each speed and angle, men then women.
pub(super) const ELBOW_FLEXION: [Grid; 2] = [
    [
        [
            Some([56.4, 13.5]),
            Some([62.9, 14.8]),
            Some([63., 12.9]),
            Some([60.3, 12.6]),
            Some([56.4, 14.]),
        ],
        [
            Some([41.2, 11.]),
            Some([43.9, 10.4]),
            Some([44.7, 10.]),
            Some([42.3, 9.5]),
            Some([35.7, 7.9]),
        ],
        [
            Some([36.1, 9.5]),
            Some([38., 8.8]),
            Some([38.7, 8.3]),
            Some([36.8, 7.5]),
            Some([27.9, 6.4]),
        ],
        [
            Some([32.1, 9.5]),
            Some([33.9, 8.1]),
            Some([33.1, 8.7]),
            Some([29.2, 8.8]),
            Some([18.7, 8.1]),
        ],
        [
            None,
            Some([30., 6.1]),
            Some([27.9, 6.]),
            Some([21.5, 6.6]),
            Some([12., 7.6]),
        ],
        [
            None,
            None,
            Some([25.7, 5.7]),
            Some([18.4, 5.]),
            Some([8.4, 7.7]),
        ],
    ],
    [
        [
            Some([26.2, 6.8]),
            Some([30.4, 7.]),
            Some([32., 6.7]),
            Some([32.4, 8.1]),
            Some([30.4, 6.4]),
        ],
        [
            Some([20.4, 3.6]),
            Some([20.8, 4.8]),
            Some([21.4, 4.9]),
            Some([20.8, 5.4]),
            Some([18.3, 5.2]),
        ],
        [
            Some([18.9, 3.7]),
            Some([19.4, 3.8]),
            Some([19.9, 4.5]),
            Some([19., 4.4]),
            Some([15.2, 4.4]),
        ],
        [
            Some([15.9, 5.]),
            Some([18.2, 3.9]),
            Some([17.9, 4.7]),
            Some([15.6, 5.2]),
            Some([11.3, 5.9]),
        ],
        [
            None,
            Some([14.4, 6.2]),
            Some([15.8, 5.]),
            Some([13.2, 4.9]),
            Some([8.1, 5.4]),
        ],
        [
            None,
            None,
            Some([14.1, 8.]),
            Some([13.2, 6.8]),
            Some([8.7, 7.5]),
        ],
    ],
];
pub(super) const ELBOW_EXTENSION: [Grid; 2] = [
    [
        [
            Some([40.2, 11.3]),
            Some([50.5, 14.7]),
            Some([52.8, 13.6]),
            Some([50.7, 11.6]),
            Some([45.4, 10.8]),
        ],
        [
            Some([26.2, 12.8]),
            Some([37.4, 11.3]),
            Some([39.6, 10.2]),
            Some([38.3, 9.9]),
            Some([36.4, 9.6]),
        ],
        [
            Some([21.9, 11.1]),
            Some([33.6, 10.6]),
            Some([35.6, 9.3]),
            Some([35.2, 9.2]),
            Some([33.7, 9.1]),
        ],
        [
            Some([15.3, 10.]),
            Some([29., 10.3]),
            Some([31.8, 9.7]),
            Some([33., 9.4]),
            Some([30.8, 10.1]),
        ],
        [
            Some([8.7, 10.]),
            Some([20.5, 10.2]),
            Some([26.1, 7.6]),
            Some([28.5, 7.7]),
            None,
        ],
        [
            Some([5.5, 7.2]),
            Some([17.1, 9.4]),
            Some([24.6, 7.2]),
            Some([26.7, 7.1]),
            None,
        ],
    ],
    [
        [
            Some([22.1, 5.5]),
            Some([27.6, 5.]),
            Some([29.2, 5.8]),
            Some([27.7, 6.4]),
            Some([25.1, 6.6]),
        ],
        [
            Some([13.5, 4.7]),
            Some([19.9, 5.8]),
            Some([22.1, 5.8]),
            Some([21.2, 6.6]),
            Some([20.4, 5.7]),
        ],
        [
            Some([10.9, 5.5]),
            Some([18.2, 5.5]),
            Some([20., 6.3]),
            Some([20., 5.5]),
            Some([19., 4.6]),
        ],
        [
            Some([7.6, 5.3]),
            Some([15.3, 5.6]),
            Some([18.1, 5.4]),
            Some([18.3, 4.8]),
            Some([17.4, 4.5]),
        ],
        [
            Some([6.2, 5.2]),
            Some([12.9, 6.]),
            Some([15.9, 5.6]),
            Some([15.8, 5.4]),
            None,
        ],
        [
            Some([3.8, 4.2]),
            Some([10.2, 5.4]),
            Some([13.3, 5.6]),
            Some([12.8, 5.4]),
            None,
        ],
    ],
];

/// `peleg_2025`: greatest torque per kilogram and its deviation while shortening and while
/// lengthening at 90 degrees per second, for flexion, extension, ulnar and radial deviation.
pub(super) const WRIST: [[[[f64; 2]; 2]; 4]; 2] = [
    [
        [[0.23, 0.06], [0.27, 0.06]],
        [[0.12, 0.03], [0.16, 0.03]],
        [[0.36, 0.09], [0.41, 0.1]],
        [[0.2, 0.05], [0.26, 0.06]],
    ],
    [
        [[0.2, 0.04], [0.21, 0.04]],
        [[0.09, 0.02], [0.12, 0.02]],
        [[0.33, 0.06], [0.34, 0.06]],
        [[0.14, 0.05], [0.18, 0.06]],
    ],
];

/// `hebert_2015`: torque per kilogram at every age from 4 to 17, girls then boys, with the mean of
/// the printed 95% interval and the deviation that follows from it for 13 people.
pub(super) const CHILDREN: [Child; 10] = [
    // Hip extension.
    [
        [
            [1.03, 0.265],
            [1.32, 0.513],
            [1.31, 0.529],
            [1.59, 0.496],
            [1.885, 0.405],
            [1.895, 0.356],
            [2.155, 0.621],
            [1.97, 0.463],
            [2.29, 0.695],
            [2.29, 0.86],
            [2.475, 0.521],
            [2.91, 0.381],
            [2.75, 0.463],
            [2.645, 0.538],
        ],
        [
            [1.16, 0.43],
            [1.295, 0.621],
            [1.41, 0.612],
            [1.585, 0.372],
            [1.955, 0.753],
            [2.42, 0.86],
            [2.375, 0.472],
            [2.55, 1.026],
            [2.81, 0.546],
            [2.84, 0.645],
            [3.16, 0.678],
            [3.275, 0.389],
            [3.715, 0.356],
            [3.345, 0.505],
        ],
    ],
    // Hip flexion.
    [
        [
            [0.71, 0.182],
            [0.82, 0.298],
            [0.77, 0.182],
            [0.92, 0.199],
            [1.025, 0.207],
            [1.065, 0.256],
            [1.115, 0.157],
            [1.115, 0.207],
            [1.115, 0.273],
            [1.18, 0.414],
            [1.325, 0.207],
            [1.515, 0.323],
            [1.37, 0.199],
            [1.475, 0.29],
        ],
        [
            [0.69, 0.116],
            [0.77, 0.149],
            [0.945, 0.256],
            [0.98, 0.182],
            [1.07, 0.281],
            [1.17, 0.314],
            [1.195, 0.323],
            [1.275, 0.273],
            [1.425, 0.372],
            [1.375, 0.306],
            [1.465, 0.306],
            [1.695, 0.141],
            [1.66, 0.248],
            [1.64, 0.364],
        ],
    ],
    // Hip abduction.
    [
        [
            [0.58, 0.182],
            [0.74, 0.248],
            [0.805, 0.306],
            [0.97, 0.397],
            [1.06, 0.215],
            [1.19, 0.331],
            [1.34, 0.265],
            [1.14, 0.215],
            [1.33, 0.281],
            [1.425, 0.389],
            [1.44, 0.331],
            [1.65, 0.331],
            [1.525, 0.306],
            [1.67, 0.463],
        ],
        [
            [0.545, 0.19],
            [0.73, 0.298],
            [0.965, 0.389],
            [1.05, 0.182],
            [1.065, 0.372],
            [1.41, 0.43],
            [1.455, 0.24],
            [1.49, 0.397],
            [1.68, 0.331],
            [1.65, 0.347],
            [1.78, 0.48],
            [2.025, 0.256],
            [2.105, 0.24],
            [2.145, 0.488],
        ],
    ],
    // Knee extension.
    [
        [
            [0.985, 0.29],
            [1.135, 0.141],
            [1.27, 0.331],
            [1.41, 0.48],
            [1.675, 0.389],
            [1.84, 0.529],
            [1.62, 0.414],
            [2.01, 0.612],
            [1.91, 0.496],
            [1.84, 0.513],
            [2.185, 0.554],
            [2.335, 0.505],
            [2.025, 0.405],
            [1.97, 0.43],
        ],
        [
            [0.87, 0.314],
            [1.11, 0.331],
            [1.23, 0.496],
            [1.545, 0.455],
            [1.625, 0.438],
            [1.89, 0.414],
            [2.055, 0.587],
            [2.09, 0.529],
            [2.485, 0.372],
            [2.29, 0.48],
            [2.58, 0.745],
            [2.655, 0.438],
            [3.015, 0.405],
            [2.885, 0.455],
        ],
    ],
    // Knee flexion.
    [
        [
            [0.565, 0.108],
            [0.725, 0.141],
            [0.79, 0.182],
            [0.945, 0.223],
            [1.015, 0.174],
            [1.085, 0.174],
            [1.13, 0.215],
            [1.23, 0.281],
            [1.22, 0.248],
            [1.185, 0.29],
            [1.41, 0.232],
            [1.355, 0.207],
            [1.34, 0.232],
            [1.32, 0.232],
        ],
        [
            [0.56, 0.165],
            [0.685, 0.141],
            [0.815, 0.24],
            [0.945, 0.19],
            [1.065, 0.256],
            [1.245, 0.29],
            [1.27, 0.232],
            [1.345, 0.223],
            [1.415, 0.306],
            [1.35, 0.248],
            [1.415, 0.223],
            [1.545, 0.24],
            [1.645, 0.108],
            [1.545, 0.207],
        ],
    ],
    // Ankle dorsiflexion.
    [
        [
            [0.185, 0.058],
            [0.2, 0.05],
            [0.185, 0.074],
            [0.235, 0.058],
            [0.275, 0.058],
            [0.255, 0.074],
            [0.26, 0.083],
            [0.22, 0.05],
            [0.28, 0.083],
            [0.295, 0.074],
            [0.325, 0.074],
            [0.31, 0.05],
            [0.32, 0.066],
            [0.345, 0.091],
        ],
        [
            [0.16, 0.066],
            [0.18, 0.066],
            [0.19, 0.066],
            [0.2, 0.05],
            [0.225, 0.074],
            [0.275, 0.091],
            [0.295, 0.074],
            [0.235, 0.025],
            [0.335, 0.074],
            [0.33, 0.05],
            [0.34, 0.066],
            [0.395, 0.074],
            [0.425, 0.058],
            [0.375, 0.074],
        ],
    ],
    // Shoulder abduction.
    [
        [
            [0.335, 0.124],
            [0.405, 0.157],
            [0.39, 0.149],
            [0.485, 0.207],
            [0.545, 0.207],
            [0.53, 0.165],
            [0.6, 0.199],
            [0.54, 0.116],
            [0.655, 0.157],
            [0.71, 0.132],
            [0.825, 0.157],
            [0.845, 0.141],
            [0.805, 0.157],
            [0.69, 0.132],
        ],
        [
            [0.34, 0.132],
            [0.39, 0.215],
            [0.46, 0.199],
            [0.505, 0.141],
            [0.525, 0.207],
            [0.625, 0.157],
            [0.665, 0.157],
            [0.71, 0.232],
            [0.815, 0.256],
            [0.85, 0.199],
            [0.92, 0.281],
            [0.92, 0.281],
            [1.1, 0.165],
            [1.13, 0.314],
        ],
    ],
    // Shoulder external rotation.
    [
        [
            [0.26, 0.099],
            [0.27, 0.066],
            [0.26, 0.083],
            [0.295, 0.074],
            [0.295, 0.058],
            [0.295, 0.058],
            [0.315, 0.074],
            [0.29, 0.083],
            [0.34, 0.066],
            [0.345, 0.041],
            [0.37, 0.066],
            [0.355, 0.041],
            [0.355, 0.074],
            [0.345, 0.041],
        ],
        [
            [0.305, 0.108],
            [0.275, 0.091],
            [0.315, 0.091],
            [0.315, 0.091],
            [0.34, 0.099],
            [0.36, 0.083],
            [0.355, 0.074],
            [0.38, 0.083],
            [0.395, 0.058],
            [0.4, 0.066],
            [0.43, 0.066],
            [0.465, 0.074],
            [0.5, 0.083],
            [0.46, 0.05],
        ],
    ],
    // Elbow flexion.
    [
        [
            [0.33, 0.099],
            [0.4, 0.099],
            [0.4, 0.132],
            [0.47, 0.116],
            [0.525, 0.108],
            [0.515, 0.108],
            [0.555, 0.124],
            [0.545, 0.108],
            [0.62, 0.116],
            [0.635, 0.141],
            [0.665, 0.124],
            [0.695, 0.074],
            [0.68, 0.116],
            [0.68, 0.083],
        ],
        [
            [0.335, 0.124],
            [0.425, 0.124],
            [0.46, 0.132],
            [0.52, 0.099],
            [0.545, 0.207],
            [0.66, 0.132],
            [0.67, 0.116],
            [0.665, 0.157],
            [0.77, 0.149],
            [0.75, 0.132],
            [0.855, 0.141],
            [0.905, 0.074],
            [1.035, 0.157],
            [0.925, 0.141],
        ],
    ],
    // Elbow extension.
    [
        [
            [0.385, 0.108],
            [0.38, 0.182],
            [0.36, 0.132],
            [0.37, 0.099],
            [0.385, 0.091],
            [0.395, 0.091],
            [0.435, 0.108],
            [0.405, 0.124],
            [0.435, 0.074],
            [0.46, 0.083],
            [0.48, 0.066],
            [0.45, 0.066],
            [0.42, 0.033],
            [0.405, 0.058],
        ],
        [
            [0.4, 0.099],
            [0.405, 0.124],
            [0.45, 0.132],
            [0.4, 0.116],
            [0.44, 0.149],
            [0.47, 0.149],
            [0.46, 0.132],
            [0.47, 0.132],
            [0.53, 0.066],
            [0.505, 0.091],
            [0.575, 0.108],
            [0.61, 0.099],
            [0.665, 0.174],
            [0.58, 0.116],
        ],
    ],
];
