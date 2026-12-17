//! Where a Schematic panel is (One Schematic step 5A): level addresses
//! (node graph spec NG-360), page addresses (NG-361) and the view each
//! level and page keeps for the session (NG-82).
//!
//! Addresses are text, `<domain>` or `<domain>:<id>` (`rig`,
//! `material:42`, `mtlx:7`), so a later domain (a mesh stack, a kit's
//! graph, a group inside a level) is one more domain name, not a new
//! variant here. Nothing in this file is saved in the scene: a panel's
//! place and view are session state (docs/ONE_SCHEMATIC_HANDOFF.md).

/// The top level's domain: the rig workspaces (NG-360).
pub(crate) const RIG: &str = "rig";
/// A group on the rig, gone into (NG-216).
pub(crate) const GROUP: &str = "group";
/// A Material Group's board (NG-360).
pub(crate) const MATERIAL: &str = "material";
/// An imported node graph, read only (NG-360).
pub(crate) const MTLX: &str = "mtlx";
/// The breadcrumb's first part on every level (NG-81).
pub(crate) const SCENE: &str = "Scene";
/// The default page's name on every level (Jason, 2026-12-13, spec Q31).
pub(crate) const DEFAULT_PAGE: &str = "Workspace";

/// One level's address: `<domain>` or `<domain>:<id>` (NG-360).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct LevelAddress(String);

impl LevelAddress {
    /// `text` as an address, or why it isn't one. The domain is a lower
    /// case word; the id, when there is one, has no spaces or `/` (which
    /// separates the page, NG-361).
    pub(crate) fn parse(text: &str) -> Result<Self, String> {
        let text = text.trim();
        let (domain, id) = match text.split_once(':') {
            Some((d, i)) => (d, Some(i)),
            None => (text, None),
        };
        let word = |s: &str| {
            s.chars().next().is_some_and(|c| c.is_ascii_lowercase())
                && s.chars().all(|c| c.is_ascii_alphanumeric())
        };
        if !word(domain) {
            return Err(format!(
                "\"{text}\" isn't a level: write rig, material:<id> or mtlx:<id>"
            ));
        }
        if let Some(id) = id
            && (id.is_empty() || id.contains(|c: char| c.is_whitespace() || c == '/' || c == ':'))
        {
            return Err(format!("\"{text}\" has no usable id after the colon"));
        }
        Ok(Self(text.to_string()))
    }

    /// The rig level.
    pub(crate) fn rig() -> Self {
        Self(RIG.into())
    }

    /// `domain:id`.
    pub(crate) fn of(domain: &str, id: u64) -> Self {
        Self(format!("{domain}:{id}"))
    }

    pub(crate) fn domain(&self) -> &str {
        self.0.split_once(':').map_or(self.0.as_str(), |(d, _)| d)
    }

    pub(crate) fn id(&self) -> Option<&str> {
        self.0.split_once(':').map(|(_, i)| i)
    }

    /// The id as a number (an item or graph id), when it is one.
    pub(crate) fn number(&self) -> Option<u64> {
        self.id()?.parse().ok()
    }

    /// A page of this level, `<level>/<page>` (NG-361): the key its view
    /// is remembered by.
    pub(crate) fn page(&self, page: &str) -> String {
        format!("{}/{page}", self.0)
    }
}

impl std::fmt::Display for LevelAddress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// One part of the breadcrumb (NG-80): the level it goes back to and the
/// text it shows. The first part is "Scene" (NG-81).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Crumb {
    pub address: LevelAddress,
    pub label: String,
}

/// The levels a panel went through, top first (`Scene › Wood › Grain`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct LevelPath(pub Vec<Crumb>);

impl LevelPath {
    /// The level shown: the last part.
    pub(crate) fn here(&self) -> Option<&Crumb> {
        self.0.last()
    }

    /// The level one up (the go-out key, NG-153), `None` at the top.
    pub(crate) fn up(&self) -> Option<&Crumb> {
        self.0.len().checked_sub(2).and_then(|i| self.0.get(i))
    }

    /// The breadcrumb as one line of text, for the status line and the
    /// panel list (`Scene › Wood`).
    pub(crate) fn text(&self) -> String {
        self.0
            .iter()
            .map(|c| c.label.as_str())
            .collect::<Vec<_>>()
            .join(" › ")
    }
}

/// A view: pan (points) and zoom.
pub(crate) type View = ([f32; 2], f32);

/// The view each level and page had when the panel left it, for the
/// session (NG-82): going back restores it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ViewMemory {
    /// The page the panel showed last frame (`<level>/<page>`).
    shown: Option<String>,
    views: std::collections::BTreeMap<String, View>,
}

impl ViewMemory {
    /// The panel shows page `key` now, with view `current`. When that is a
    /// different page from last frame, `current` is kept for the page it
    /// left, and the view `key` had is returned (`None`: never seen, so it
    /// keeps the view it opened with). The same page returns `None`.
    pub(crate) fn show(&mut self, key: &str, current: View) -> Option<View> {
        if self.shown.as_deref() == Some(key) {
            return None;
        }
        if let Some(left) = self.shown.replace(key.to_string()) {
            self.views.insert(left, current);
        }
        self.views.get(key).copied()
    }
}

/// The value of `name:value` in a command's words (`level:material:4`),
/// the first one if given twice. Values with spaces are written in braces
/// (`page:{My Page}`), as elsewhere in the command language.
pub(crate) fn word_arg(rest: &str, name: &str) -> Option<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut braces = false;
    for c in rest.chars() {
        match c {
            '{' if !braces => braces = true,
            '}' if braces => braces = false,
            c if c.is_whitespace() && !braces => {
                if !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
            }
            c => word.push(c),
        }
    }
    if !word.is_empty() {
        words.push(word);
    }
    words.into_iter().find_map(|w| {
        w.split_once(':')
            .filter(|(key, _)| *key == name)
            .map(|(_, value)| value.to_string())
    })
}
