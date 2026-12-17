//! The scoped input map (input-map spec 2026-12-04, IM-01..05, IM-20..23;
//! Jason 2026-12-04 "build it now").
//!
//! A [`Binding`] is a chord, the command line it runs, and its [`Scope`]:
//! which panel the pointer must be over, which selection modes and tool
//! states it works in, which tools must be active and which spot of the
//! panel. The dispatcher (`key_dispatch.rs`) reads scopes from here, not
//! from code: of the bindings that match a key press, the most specific
//! scope wins (IM-22), and two equally specific ones are a clash.
//!
//! A command's default scope is where the command itself works
//! (`input::available`), narrowed to the panel its job needs (view keys
//! over a view, Render window keys in that window). A binding can name a
//! narrower or panel-specific scope; the Items list's L is one.
use crate::input_devices::input;
use operandi_core::Mode;
use serde::{Deserialize, Serialize};

/// The UV region within viewport shortcut scope (UVT-312).
pub(crate) const UV_VIEW_REGION: &str = "uv";

/// The selection modes, in [`When`] bit order.
pub const MODES: [Mode; 4] = [Mode::Vertex, Mode::Edge, Mode::Polygon, Mode::Item];

/// The panel a key press goes to (IM-02): the one under the pointer, or a
/// focused list (KM-10).
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Panel {
    /// Anywhere in the main window (the global map).
    #[default]
    Any,
    /// A 3D or UV view.
    View,
    /// The Items list.
    ItemsList,
    /// The Render window (its own OS window).
    RenderWindow,
    /// The Mesh Stack panel (its Ctrl+G groups the picked rows, MSS-Q11).
    MeshStack,
    /// The Channels panel (CHL-62, CHL-65: its S, I and O keys).
    ChannelsList,
    /// A Schematic panel, any level (One Schematic 5A; node graph spec
    /// NG-240: its keys work only with the pointer over the canvas).
    Schematic,
}

/// The selection modes and tool states a binding works in: one bit per
/// mode (in [`MODES`] order) and per "no tool / tool active".
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct When(pub u8);

impl When {
    /// Every mode, with or without a tool.
    pub const ALL: Self = Self(0xff);
    /// Every mode, no tool active (the even bits).
    pub const IDLE: Self = Self(0x55);

    fn bit(mode: Mode, live: bool) -> u8 {
        let index = MODES.iter().position(|m| *m == mode).unwrap_or(0);
        1 << (index * 2 + usize::from(live))
    }

    /// Whether it includes `mode` with (`live`) or without a tool.
    pub fn has(self, mode: Mode, live: bool) -> bool {
        self.0 & Self::bit(mode, live) != 0
    }

    /// Where `action`'s command works (`input::available`).
    pub fn of_action(action: &str) -> Self {
        let mut bits = 0;
        for mode in MODES {
            for live in [false, true] {
                if input::available(action, mode, live) {
                    bits |= Self::bit(mode, live);
                }
            }
        }
        Self(bits)
    }

    /// The modes switched on in `modes` (in [`MODES`] order), with no
    /// tool (`idle`) and/or with one (`live`).
    pub fn from_parts(modes: [bool; 4], idle: bool, live: bool) -> Self {
        let mut bits = 0;
        for (mode, on) in MODES.into_iter().zip(modes) {
            if on && idle {
                bits |= Self::bit(mode, false);
            }
            if on && live {
                bits |= Self::bit(mode, true);
            }
        }
        Self(bits)
    }

    /// Whether some mode and tool state is in both.
    pub fn overlaps(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }
}

impl Default for When {
    fn default() -> Self {
        Self::ALL
    }
}

/// Where a binding works (IM-01). Every part left at its default means
/// "any".
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Scope {
    #[serde(default, skip_serializing_if = "is_default")]
    pub panel: Panel,
    #[serde(default, skip_serializing_if = "is_default")]
    pub when: When,
    /// Tools (by label), one of which must be active (IM-04). Empty: any.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<String>,
    /// A named spot inside the panel (IM-05). None: anywhere in it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
}

fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

/// Where a key press happens, as the scopes read it.
#[derive(Clone, Debug)]
pub struct Here<'a> {
    pub panel: Panel,
    pub mode: Mode,
    pub live: bool,
    /// The active tool's label, if any.
    pub tool: Option<&'a str>,
    /// The spot under the pointer inside the panel, if it has names.
    pub region: Option<&'a str>,
}

impl Scope {
    /// The default scope of a key for `action` (see the module comment).
    pub fn of_action(action: &str) -> Self {
        let panel = if crate::image_viewer_ui::is_viewer_action(action) {
            Panel::RenderWindow
        } else if action == input::UV_TEAR_OFF_ACTION
            || action.ends_with(" View")
            || action == "Drop Selection"
            || (crate::viewport_buttons::pointer_view_action(action)
                && !crate::viewport_buttons::is_maximize(action))
        {
            // SC-080 / UIC-70: these act on the view under the pointer.
            Panel::View
        } else {
            Panel::Any
        };
        let tools = match action {
            "Drop Cube" => vec![operandi_core::Tool::Box.label().to_owned()],
            // PIE-E2: the Brushes pie's B needs a sculpt or paint brush.
            a if crate::pie_menu::tool_scoped(a) => {
                vec![crate::pie_menu::BRUSH_SCOPE_TOOL.to_owned()]
            }
            _ => vec![],
        };
        Self {
            panel,
            when: When::of_action(action),
            tools,
            region: (action == input::UV_TEAR_OFF_ACTION).then(|| UV_VIEW_REGION.to_owned()),
        }
    }

    /// Whether the binding works `here`.
    pub fn applies(&self, here: &Here<'_>) -> bool {
        (self.panel == Panel::Any || self.panel == here.panel)
            && self.when.has(here.mode, here.live)
            && (self.tools.is_empty()
                || here.tool.is_some_and(|t| self.tools.iter().any(|s| s == t)))
            && self
                .region
                .as_deref()
                .is_none_or(|r| here.region == Some(r))
    }

    /// How specific the scope is (IM-22: tool state > region > panel >
    /// selection mode); the most specific matching binding wins.
    pub fn specificity(&self) -> u8 {
        const TOOL: u8 = 8;
        const REGION: u8 = 4;
        const PANEL: u8 = 2;
        const MODE: u8 = 1;
        let mut score = 0;
        if !self.tools.is_empty() {
            score += TOOL;
        }
        if self.region.is_some() {
            score += REGION;
        }
        if self.panel != Panel::Any {
            score += PANEL;
        }
        if self.when != When::ALL {
            score += MODE;
        }
        score
    }

    /// Whether some key press could reach both scopes.
    pub fn overlaps(&self, other: &Self) -> bool {
        let window = |p: Panel| p == Panel::RenderWindow;
        let panels = self.panel == other.panel
            || (window(self.panel) == window(other.panel)
                && (self.panel == Panel::Any || other.panel == Panel::Any));
        let tools = self.tools.is_empty()
            || other.tools.is_empty()
            || self.tools.iter().any(|t| other.tools.contains(t));
        let regions =
            self.region.is_none() || other.region.is_none() || self.region == other.region;
        panels && tools && regions && self.when.overlaps(other.when)
    }

    /// Whether the two can fire on the same key press with neither winning:
    /// they overlap and are as specific as each other (IM-35: a more
    /// specific one simply wins there).
    pub fn clashes(&self, other: &Self) -> bool {
        self.overlaps(other) && self.specificity() == other.specificity()
    }
}

/// One key (IM-01): a chord, the command line it runs, and where.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Binding {
    pub chord: String,
    pub command: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub scope: Scope,
}

impl Binding {
    /// The key an Input Map row stands for: its action's command, with
    /// the action's default scope.
    pub fn row(action: &str, chord: &str) -> Self {
        Self {
            chord: chord.to_owned(),
            command: action.to_owned(),
            scope: Scope::of_action(action),
        }
    }

    /// Whether this binding's chord is the pressed key.
    pub fn matches(&self, key: eframe::egui::Key, modifiers: eframe::egui::Modifiers) -> bool {
        input::matches_chord(&self.chord, key, modifiers)
    }
}

/// The whole map: every binding, any number per command (IM-32).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyMap {
    pub bindings: Vec<Binding>,
}

impl KeyMap {
    /// The keys of an action -> chord map (the Input Map's rows), each
    /// with its action's default scope, then the extra keys (IM-32).
    pub fn new(actions: &std::collections::BTreeMap<String, String>, extras: &[Binding]) -> Self {
        let bindings = actions
            .iter()
            .filter(|(_, chord)| !chord.is_empty())
            .map(|(action, chord)| Binding::row(action, chord))
            .chain(extras.iter().filter(|b| !b.chord.is_empty()).cloned())
            .collect();
        Self { bindings }
    }

    /// The factory map: the factory rows and extra keys.
    pub fn factory() -> Self {
        Self::new(&input::default_bindings(), &default_extra_keys())
    }

    /// The bindings that win for one key press (IM-22): of those `fires`
    /// accepts (chord and scope match), the most specific. More than one
    /// is a clash.
    pub fn resolve(&self, mut fires: impl FnMut(&Binding) -> bool) -> Vec<&Binding> {
        let mut hits: Vec<&Binding> = self.bindings.iter().filter(|b| fires(b)).collect();
        let best = hits.iter().map(|b| b.scope.specificity()).max();
        hits.retain(|b| Some(b.scope.specificity()) == best);
        hits
    }
}

/// The command Ctrl+G runs over the Mesh Stack panel.
pub const GROUP_STACK_ROWS: &str = "Group Stack Rows";

/// The actions the Channels panel's own keys run (CHL-62, CHL-65).
pub const SELECT_INPUT_ITEMS: &str = "Select Input Items";
pub const SELECT_OUTPUT_ITEMS: &str = "Select Output Items";

/// The factory's extra keys: keys beyond each command's own row (IM-32),
/// usually panel keys (IM-24).
/// A global extra key that shows or hides `zone`.
fn zone_key(chord: &str, zone: crate::window_pie::Zone) -> Binding {
    Binding {
        chord: chord.into(),
        command: zone.line(),
        scope: Scope::default(),
    }
}

pub fn default_extra_keys() -> Vec<Binding> {
    vec![
        // #1449 / UIC-160: use the same command as Shift+A to reveal the
        // selected item in the list, regardless of selection mode.
        Binding {
            chord: "F".into(),
            command: "Frame Selection".into(),
            scope: Scope {
                panel: Panel::ItemsList,
                ..Scope::default()
            },
        },
        // Over the Items list, L adds a locator in every selection mode,
        // wherever L does something else over the views (#504, Jason
        // 2026-12-04; IM-24). Not while a tool is active: the Add
        // Locator row isn't either.
        Binding {
            chord: "L".into(),
            command: "Add Locator".into(),
            scope: Scope {
                panel: Panel::ItemsList,
                when: When::IDLE,
                ..Scope::default()
            },
        },
        // Over the Mesh Stack panel, Ctrl+G groups the picked selection or
        // falloff rows in place, like the row menu's Group (MSS-Q11,
        // provisional: Operandi's own key). Elsewhere it stays Parent to
        // Group Locator (N11).
        Binding {
            chord: "Ctrl+G".into(),
            command: GROUP_STACK_ROWS.into(),
            scope: Scope {
                panel: Panel::MeshStack,
                ..Scope::default()
            },
        },
        // CHL-213: over a 3D view C toggles Channel Haul (C is unbound
        // there; the Render window's C is its own scope).
        Binding {
            chord: crate::anim::channel_haul_ui::KEY.into(),
            command: crate::anim::channel_haul_ui::ACTION.into(),
            scope: Scope {
                panel: Panel::View,
                ..Scope::default()
            },
        },
        // Over the Channels panel (CHL-62, CHL-65): S keys the selected
        // channels in every selection mode (where S is Slide over the
        // views), I and O select the items that drive / are driven by them.
        Binding {
            chord: "S".into(),
            command: "Key Selected Channels".into(),
            scope: Scope {
                panel: Panel::ChannelsList,
                ..Scope::default()
            },
        },
        Binding {
            chord: "I".into(),
            command: SELECT_INPUT_ITEMS.into(),
            scope: Scope {
                panel: Panel::ChannelsList,
                ..Scope::default()
            },
        },
        Binding {
            chord: "O".into(),
            command: SELECT_OUTPUT_ITEMS.into(),
            scope: Scope {
                panel: Panel::ChannelsList,
                ..Scope::default()
            },
        },
        // Over a Schematic, Cmd+Up (Ctrl+Up off macOS) goes up a level
        // (NG-153; Jason on #1289). Elsewhere Ctrl+Up stays First Key.
        Binding {
            // `schematic_editor::LEVEL_UP_KEY` / `LEVEL_UP` (a test
            // checks they agree).
            chord: "Cmd+ArrowUp".into(),
            command: "operandi.graph.levelUp".into(),
            scope: Scope {
                panel: Panel::Schematic,
                ..Scope::default()
            },
        },
        // The top bar's zone toggles (#809, zone_toggles.rs), anywhere in
        // the window: Cmd+keypad 4 / 2 / 6 for the Left, Lower and Right
        // zones, laid out as the keypad's arrows (Jason, 2026-12-15; Ctrl
        // off macOS). Keypad keys only, so main-row Ctrl+2/4/6 stay with
        // their pies. Extra keys, as they run a line with an argument; the
        // tooltips name them (UIC-04), the buttons themselves show no key.
        zone_key("Cmd+Numpad4", crate::window_pie::Zone::Left),
        zone_key("Cmd+Numpad2", crate::window_pie::Zone::Lower),
        zone_key("Cmd+Numpad6", crate::window_pie::Zone::Right),
        // Over a Schematic, P pins or unpins the selected nodes (NG-212e,
        // NG-240).
        Binding {
            chord: "P".into(),
            command: "operandi.graph.pinSelection".into(),
            scope: Scope {
                panel: Panel::Schematic,
                ..Scope::default()
            },
        },
        // Over a Schematic, X arms the cut line (NG-184a, NG-240): the
        // next left-drag cuts the wires it crosses.
        Binding {
            chord: "X".into(),
            command: "operandi.graph.tool value:cut".into(),
            scope: Scope {
                panel: Panel::Schematic,
                ..Scope::default()
            },
        },
    ]
}
