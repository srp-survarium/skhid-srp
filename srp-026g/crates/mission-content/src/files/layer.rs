//! To whom a file belongs, as its path says.

/// To whom a file belongs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Layer {
    /// To every mission.
    Shared,
    /// To every mission on the map of this name.
    Map(String),
    /// To one mission, as this part of it.
    Mission(Part),
}

/// What a file is in its mission. A stage is named like its file; a chapter and the mission are named like
/// their folders.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    Head(String),
    Stage {
        name: String,
        chapter: Option<String>,
    },
    Chapter(String),
    /// A track, a talk and everything else that may be live beside any stage.
    Other,
}

impl Layer {
    /// Of the file at `path`, from the missions' folder.
    pub fn of(path: &str) -> Layer {
        let stage = |file: &str, chapter: Option<&&str>| Part::Stage {
            name: file.strip_suffix(".kdl").unwrap_or(file).to_owned(),
            chapter: chapter.map(ToString::to_string),
        };
        Layer::Mission(match path.split('/').collect::<Vec<_>>().as_slice() {
            ["shared", ..] => return Layer::Shared,
            ["maps", map, ..] => return Layer::Map(map.to_string()),
            [mission, "mission.kdl"] => Part::Head(mission.to_string()),
            [_, "stages", chapter, "chapter.kdl"] => Part::Chapter(chapter.to_string()),
            [_, "stages", chapter, file] => stage(file, Some(chapter)),
            [_, "stages", file] => stage(file, None),
            _ => Part::Other,
        })
    }

    /// Whether something that is started in the one file, and ends with its stage or chapter, can still last
    /// while a line of the other is live.
    pub fn lasts_beside(&self, other: &Layer) -> bool {
        let (Layer::Mission(one), Layer::Mission(other)) = (self, other) else {
            return true;
        };
        match (one, other) {
            (Part::Stage { name: one, .. }, Part::Stage { name: other, .. })
            | (Part::Chapter(one), Part::Chapter(other)) => one == other,
            (Part::Stage { chapter, .. }, Part::Chapter(name))
            | (Part::Chapter(name), Part::Stage { chapter, .. }) => chapter.as_ref() == Some(name),
            (Part::Head(_) | Part::Other, _) | (_, Part::Head(_) | Part::Other) => true,
        }
    }
}
