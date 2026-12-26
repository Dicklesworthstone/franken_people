//! Published measurements of the leg muscles, and the line along which each one pulls.
//! The numbers are facts from the cited papers. The lines are drawn on the bones authored here.
use super::Bone::{self, *};
use Step::*;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Source {
    pub id: &'static str,
    pub citation: &'static str,
    pub url: &'static str,
    pub sample: &'static str,
}

/// A mean as printed. `sd` is the standard deviation between limbs.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Measured {
    pub mean: f64,
    pub sd: Option<f64>,
    pub limbs: Option<u32>,
    pub source: &'static str,
}

/// One piece of a line of pull, on the reference form. Millimetres, left leg.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    /// A site fixed to one bone.
    At(Bone, [f64; 3]),
    /// The rounded end of the thigh bone, about the centre of the knee. A tendon slides over it
    /// and lifts off when the straight way is shorter.
    Round { radius_mm: f64, behind: bool },
}

/// `None` means that no measurement was found. Nothing stands in for it.
#[derive(Debug, Serialize)]
pub struct Muscle {
    /// The same name as in the anatomy catalogue, without the side.
    pub id: &'static str,
    /// Fibre length at a sarcomere length of 2.7 µm.
    pub fibre_cm: Option<Measured>,
    /// Sarcomere length in the limb as it was fixed.
    pub sarcomere_um: Option<Measured>,
    pub pennation_deg: Option<Measured>,
    /// Physiological cross-section in old age, along the tendon.
    pub area_cm2: Option<Measured>,
    /// Volume in living young women.
    pub volume_cm3: Option<Measured>,
    pub line: &'static [Step],
}

pub const SOURCES: &[Source] = &[
    Source {
        id: "ward_2009",
        citation: "Ward SR, Eng CM, Smallwood LH, Lieber RL. Are current measurements of lower extremity muscle architecture accurate? Clin Orthop Relat Res 2009;467(4):1074-1082, Table 3",
        url: "https://doi.org/10.1007/s11999-008-0594-8",
        sample: "21 fixed lower limbs, 9 male to 12 female, 83 ± 9 years, 168.4 ± 9.3 cm, 82.7 ± 15.3 kg",
    },
    Source {
        id: "handsfield_2014",
        citation: "Handsfield GG, Meyer CH, Hart JM, Abel MF, Blemker SS. Relationships of 35 lower limb muscles to height and body mass quantified using MRI. J Biomech 2014;47(3):631-638. Volumes of the young women as printed by Montefiori E and others, PLoS One 2020;15(12):e0242973, Table 2",
        url: "https://doi.org/10.1371/journal.pone.0242973",
        sample: "8 limbs of healthy women, 30 ± 8 years, by MRI. The table omits their height and weight",
    },
    Source {
        id: "rothwell_2019",
        citation: "Rothwell DT, Fong DTP, Stapley SA, Williams DJ. A clinically applicable tool for rapidly estimating muscle volume using ultrasound images. Eur J Appl Physiol 2019;119(11):2685-2699, Table 2",
        url: "https://doi.org/10.1007/s00421-019-04242-2",
        sample: "18 active men, 29.0 ± 5.6 years, 1.81 ± 0.07 m, 79.8 ± 10.9 kg, by MRI. Totals of muscle groups",
    },
    Source {
        id: "arnold_2010",
        citation: "Arnold EM, Ward SR, Lieber RL, Delp SL. A model of the lower limb for analysis of human movement. Ann Biomed Eng 2010;38(2):269-279",
        url: "https://doi.org/10.1007/s10439-009-9852-5",
        sample: "The limbs of ward_2009 and earlier dissections",
    },
    Source {
        id: "gollapudi_2009",
        citation: "Gollapudi SK, Lin DC. Experimental determination of sarcomere force-length relationship in type-I human skeletal muscle fibers. J Biomech 2009;42(13):2011-2016, abstract",
        url: "https://doi.org/10.1016/j.jbiomech.2009.06.013",
        sample: "Single human fibres without their membrane",
    },
    Source {
        id: "raiteri_2023",
        citation: "Raiteri BJ, Lauret L, Hahn D. The force-length relation of the young adult human tibialis anterior. PeerJ 2023;11:e15693",
        url: "https://doi.org/10.7717/peerj.15693",
        sample: "16 young adults. Quotes Walker and Schrodt (1974) for the shortest working sarcomere",
    },
    Source {
        id: "gordon_1966",
        citation: "Gordon AM, Huxley AF, Julian FJ. The variation in isometric tension with sarcomere length in vertebrate muscle fibres. J Physiol 1966;184(1):170-192, abstract",
        url: "https://doi.org/10.1113/jphysiol.1966.sp007909",
        sample: "Single frog fibres",
    },
    Source {
        id: "persad_2024",
        citation: "Persad LS, Wang Z, Pino PA, Binder-Markey BI, Kaufman KR, Lieber RL. Specific tension of human muscle in vivo: a systematic review. J Appl Physiol 2024;137(4):945-962, abstract",
        url: "https://doi.org/10.1152/japplphysiol.00296.2024",
        sample: "30 studies with 96 values between 2 and 73 N/cm²",
    },
];

/// Muscles that move the hip, knee or ankle and are absent from the anatomy catalogue. Without
/// them, bending the hip and lifting the foot come out too weak.
pub const NOT_DRAWN: &[&str] = &[
    "psoas",
    "iliacus",
    "gluteus minimus",
    "adductor brevis",
    "pectineus",
    "deep rotators of the hip",
    "extensor hallucis longus",
    "fibularis tertius",
    "plantaris",
];

const fn living([mean, sd]: [f64; 2]) -> Option<Measured> {
    Some(Measured {
        mean,
        sd: Some(sd),
        limbs: Some(8),
        source: "handsfield_2014",
    })
}

#[allow(clippy::too_many_arguments)]
const fn dissected(
    id: &'static str,
    limbs: u32,
    fibre: [f64; 2],
    sarcomere: [f64; 2],
    pennation: [f64; 2],
    area: [f64; 2],
    volume_cm3: Option<Measured>,
    line: &'static [Step],
) -> Muscle {
    const fn ward([mean, sd]: [f64; 2], limbs: u32) -> Option<Measured> {
        Some(Measured {
            mean,
            sd: Some(sd),
            limbs: Some(limbs),
            source: "ward_2009",
        })
    }
    Muscle {
        id,
        fibre_cm: ward(fibre, limbs),
        sarcomere_um: ward(sarcomere, limbs),
        pennation_deg: ward(pennation, limbs),
        area_cm2: ward(area, limbs),
        volume_cm3,
        line,
    }
}

/// Limbs, then fibre length in cm, fixed sarcomere length in µm, pennation in degrees and area
/// in cm², each with its standard deviation. Then the living volume in cm³ and the line.
// One muscle's sarcomeres measure 3.14 µm, which is not meant as π.
#[allow(clippy::approx_constant)]
#[rustfmt::skip]
pub const MUSCLES: &[Muscle] = &[
    dissected("GLUTEUS_MAXIMUS", 18, [15.69, 2.57], [2.6, 0.36], [21.9, 26.2], [33.4, 8.8], living([747.3, 92.7]), &[At(Pelvis, [48.5, 66.8, 1006.8]), At(Pelvis, [75., 72., 930.]), At(Thigh, [135., 38., 880.]), At(Thigh, [131.6, 9., 855.1])]),
    dissected("GLUTEUS_MEDIUS", 16, [7.33, 1.57], [2.4, 0.18], [20.5, 17.3], [33.8, 14.4], living([286.1, 25.2]), &[At(Pelvis, [108.2, 27.7, 1032.6]), At(Thigh, [132.9, 18.6, 928.3])]),
    // Arnold and colleagues print this fibre length after Friederich and Brand (1990).
    Muscle { id: "TENSOR_FASCIAE_LATAE", fibre_cm: Some(Measured { mean: 9.5, sd: None, limbs: None, source: "arnold_2010" }), sarcomere_um: None, pennation_deg: None, area_cm2: None, volume_cm3: living([50.3, 21.6]), line: &[At(Pelvis, [121.1, -26., 1028.1]), At(Thigh, [156., -32., 808.]), At(Thigh, [132., -12., 520.]), At(Shank, [119.7, -23., 469.1])] },
    dissected("ADDUCTOR_LONGUS", 20, [10.82, 2.02], [3., 0.37], [7.1, 3.4], [6.5, 2.2], living([143., 32.5]), &[At(Pelvis, [16.6, -51., 908.5]), At(Thigh, [97.1, -7.9, 661.4])]),
    dissected("ADDUCTOR_MAGNUS", 17, [14.44, 2.74], [2.19, 0.32], [15.5, 7.3], [20.5, 7.8], living([468.8, 86.1]), &[At(Pelvis, [53.6, 33.9, 875.7]), At(Thigh, [78.7, 6.7, 544.6])]),
    dissected("GRACILIS", 19, [22.78, 4.38], [3.24, 0.21], [8.2, 2.5], [2.2, 0.8], living([88.5, 17.6]), &[At(Pelvis, [25.5, -23.1, 895.3]), Round { radius_mm: 25., behind: true }, At(Shank, [73.6, -26.2, 456.6])]),
    dissected("SARTORIUS", 20, [40.3, 4.63], [3.11, 0.19], [1.3, 1.8], [1.9, 0.7], living([123.1, 15.2]), &[At(Pelvis, [120.2, -48.6, 1019.1]), At(Thigh, [74., -40., 760.]), Round { radius_mm: 17., behind: true }, At(Shank, [79.2, -29.2, 441.5])]),
    dissected("RECTUS_FEMORIS", 21, [7.59, 1.28], [2.42, 0.3], [13.9, 3.5], [13.5, 5.], living([216.5, 28.5]), &[At(Pelvis, [101.6, -39.4, 977.7]), At(Thigh, [97., -52., 566.]), Round { radius_mm: 42., behind: false }, At(Shank, [94.7, -37.5, 442.6])]),
    dissected("VASTUS_LATERALIS", 19, [9.94, 1.76], [2.14, 0.29], [18.4, 6.8], [35.1, 16.1], living([699.1, 102.]), &[At(Thigh, [150.5, -5.3, 902.4]), At(Thigh, [112., -48., 548.]), Round { radius_mm: 42., behind: false }, At(Shank, [94.7, -37.5, 442.6])]),
    dissected("VASTUS_MEDIALIS", 19, [9.68, 2.3], [2.24, 0.46], [29.6, 6.9], [20.6, 7.2], living([354.6, 45.4]), &[At(Thigh, [108.9, -15.2, 828.9]), At(Thigh, [86., -46., 548.]), Round { radius_mm: 42., behind: false }, At(Shank, [94.7, -37.5, 442.6])]),
    dissected("VASTUS_INTERMEDIUS", 20, [9.93, 2.03], [2.17, 0.42], [4.5, 4.5], [16.7, 6.9], living([230.6, 46.6]), &[At(Thigh, [124.5, -21., 877.6]), At(Thigh, [97., -46., 560.]), Round { radius_mm: 42., behind: false }, At(Shank, [94.7, -37.5, 442.6])]),
    dissected("BICEPS_FEMORIS_LONG_HEAD", 18, [9.76, 2.62], [2.35, 0.28], [11.6, 5.5], [11.3, 4.8], living([195.6, 36.9]), &[At(Pelvis, [59.6, 42.7, 879.4]), At(Shank, [135.5, 9.4, 466.4])]),
    dissected("BICEPS_FEMORIS_SHORT_HEAD", 19, [11.03, 2.06], [3.31, 0.17], [12.3, 3.6], [5.1, 1.7], living([78.3, 20.8]), &[At(Thigh, [120.4, -2.5, 767.7]), At(Shank, [135.5, 9.4, 466.4])]),
    dissected("SEMITENDINOSUS", 19, [19.3, 4.12], [2.89, 0.28], [12.9, 4.9], [4.8, 2.], living([146.4, 26.6]), &[At(Pelvis, [59.6, 42.7, 879.4]), Round { radius_mm: 28., behind: true }, At(Shank, [73.8, -22.5, 448.])]),
    dissected("SEMIMEMBRANOSUS", 19, [6.9, 1.83], [2.61, 0.25], [15.1, 3.4], [18.4, 7.5], living([218.8, 34.3]), &[At(Pelvis, [69.5, 41.5, 888.2]), At(Shank, [71.9, 9.8, 478.7])]),
    Muscle { id: "POPLITEUS", fibre_cm: None, sarcomere_um: None, pennation_deg: None, area_cm2: None, volume_cm3: None, line: &[At(Thigh, [127., 6., 521.]), At(Shank, [81.8, 2.9, 439.])] },
    dissected("GASTROCNEMIUS_MEDIAL_HEAD", 20, [5.1, 0.98], [2.59, 0.26], [9.9, 4.4], [21.1, 5.7], living([242.8, 36.8]), &[At(Thigh, [76.8, 15.8, 523.8]), Round { radius_mm: 22., behind: true }, At(Shank, [101., 47., 151.]), At(Foot, [99.4, 50.5, 37.8])]),
    dissected("GASTROCNEMIUS_LATERAL_HEAD", 20, [5.88, 0.95], [2.71, 0.24], [12., 3.1], [9.7, 3.3], living([134.9, 17.6]), &[At(Thigh, [116.5, 13.8, 525.2]), Round { radius_mm: 22., behind: true }, At(Shank, [101., 47., 151.]), At(Foot, [99.4, 50.5, 37.8])]),
    dissected("SOLEUS", 19, [4.4, 0.99], [2.12, 0.24], [28.3, 10.1], [51.8, 14.9], living([409.8, 70.4]), &[At(Shank, [104.2, 2.9, 439.1]), At(Shank, [101., 47., 151.]), At(Foot, [99.4, 50.5, 37.8])]),
    dissected("TIBIALIS_ANTERIOR", 21, [6.83, 0.79], [3.14, 0.16], [9.6, 3.1], [10.9, 3.], living([120.6, 22.2]), &[At(Shank, [114.5, -31.4, 477.3]), At(Shank, [115., -20., 182.]), At(Foot, [89., -25., 78.]), At(Foot, [75.4, -49.1, 51.2])]),
    dissected("TIBIALIS_POSTERIOR", 20, [3.78, 0.49], [2.56, 0.32], [13.7, 4.1], [14.4, 4.9], living([94.8, 12.]), &[At(Shank, [106.1, -0.1, 430.5]), At(Shank, [80., 16., 84.]), At(Foot, [80., 10., 66.]), At(Foot, [71.2, -32., 43.3])]),
    dissected("FIBULARIS_LONGUS", 19, [5.08, 0.63], [2.72, 0.25], [14.1, 5.1], [10.4, 3.8], None, &[At(Shank, [136.5, -0.7, 460.7]), At(Shank, [128., 23., 70.]), At(Foot, [128., 18., 50.]), At(Foot, [130., -38., 22.])]),
    dissected("FIBULARIS_BREVIS", 20, [4.54, 0.65], [2.76, 0.19], [11.5, 3.], [4.9, 2.], None, &[At(Shank, [129.3, 13.3, 355.9]), At(Shank, [128., 21., 70.]), At(Foot, [128., 16., 54.]), At(Foot, [138.9, -56.3, 26.9])]),
    dissected("EXTENSOR_DIGITORUM_LONGUS", 21, [6.93, 1.14], [3.12, 0.2], [10.8, 2.8], [5.6, 1.7], None, &[At(Shank, [128.3, -6.4, 453.6]), At(Shank, [112., -24., 104.]), At(Foot, [113., -31., 74.]), At(Foot, [112.7, -110.4, 33.4])]),
    dissected("FLEXOR_DIGITORUM_LONGUS", 19, [4.46, 1.06], [2.56, 0.25], [13.6, 4.7], [4.4, 2.], None, &[At(Shank, [89.2, 4.5, 403.9]), At(Shank, [80., 20., 84.]), At(Foot, [80., 14., 62.]), At(Foot, [82.5, -41.7, 32.2])]),
    dissected("FLEXOR_HALLUCIS_LONGUS", 19, [5.27, 1.29], [2.37, 0.24], [16.9, 4.6], [6.9, 2.7], None, &[At(Shank, [121.7, 15.1, 355.1]), At(Shank, [96., 27., 84.]), At(Foot, [90., 24., 52.]), At(Foot, [77.3, -58.2, 28.9])]),
];
