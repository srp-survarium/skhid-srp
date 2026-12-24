// SPDX-License-Identifier: GPL-3.0-or-later
//! The cameras.

use frame::Detail;

use crate::caster::Pose;

pub struct Camera {
    pub name: &'static str,
    pub pose: Pose,
    pub detail: Detail,
}

/// The game's own angle, in degrees.
const FOV: f64 = 65.0;

/// Of a map's project, `<level>/<variant>`. The last one of each asks for the levels of detail too.
pub fn of(project: &str) -> Option<[Camera; 4]> {
    let camera = |name, at, look| Camera {
        name,
        pose: Pose { at, look, fov: FOV },
        detail: Detail::Maximum,
    };
    let far = |name, at, look| Camera {
        detail: Detail::Normal,
        ..camera(name, at, look)
    };
    Some(match project {
        "level_07/day_4" => [
            camera(
                "laboratory",
                [75.242, 22.263, -6.653],
                [0.8643, 0.0, -0.503],
            ),
            camera(
                "supplies",
                [40.362, 20.909, -27.487],
                [0.9268, -0.2689, 0.2622],
            ),
            camera(
                "other supplies",
                [-39.906, 22.8, -27.433],
                [0.7, -0.05, 0.7],
            ),
            far("glass floor", [58.4, 20.76, -14.9], [-0.9563, -0.1, 0.2924]),
        ],
        "v032a_level_09/day_4" => [
            camera("first side", [-72.282, 7.5, 20.877], [-1.0, 0.02, -0.3]),
            camera("other side", [86.057, 6.9, -36.629], [-1.0, -0.05, 0.4]),
            camera("from above", [-38.0, 45.0, -120.0], [0.3, -0.5, 1.0]),
            far(
                "from above, by level",
                [0.0, 60.0, 110.0],
                [-0.2, -0.5, -1.0],
            ),
        ],
        "level_03/day_4" => [
            camera("first side", [31.756, 2.0, 5.394], [-0.6, 0.05, -1.0]),
            camera("other side", [-23.282, 2.0, -68.159], [0.5, 0.1, 1.0]),
            camera("from above", [0.0, 50.0, -120.0], [0.0, -0.4, 1.0]),
            far(
                "from above, by level",
                [70.0, 45.0, 40.0],
                [-1.0, -0.5, -0.8],
            ),
        ],
        "v069d_level_01/day_4" => [
            camera("first side", [64.521, 19.9, 24.552], [-1.0, 0.05, -0.4]),
            camera("house", [32.03, 24.9, -48.606], [0.4, -0.1, 1.0]),
            camera("from above", [0.0, 70.0, -120.0], [0.0, -0.4, 1.0]),
            far(
                "from above, by level",
                [90.0, 65.0, 60.0],
                [-1.0, -0.5, -0.8],
            ),
        ],
        _ => return None,
    })
}
