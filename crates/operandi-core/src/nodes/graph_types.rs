//! Port types of the node graph model (docs/design/node-graph, page 02,
//! NG-21..22, NG-27). Every port has exactly one type: there is no "any"
//! type in any domain (NG-21).
//!
//! The list is open (NG-21b): value types are shared by every domain,
//! domains add data types such as `mesh` (NG-21a), and a kit can add its
//! own ([`PortType::Kit`]), which connects only to the same type.

use std::fmt;

/// The type of a port (NG-21, NG-21a, NG-21b).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum PortType {
    /// One floating-point value.
    Number,
    /// A whole number (choice channels).
    Integer,
    /// On or off (toggle channels).
    Boolean,
    /// Two numbers, `x`, `y` (a UV's are named `u`, `v`).
    Vector2,
    /// Three numbers, `x`, `y`, `z` (also an Euler rotation, NG-27).
    Vector3,
    /// Four numbers, `x`, `y`, `z`, `w`.
    Vector4,
    /// A colour: `r`, `g`, `b`.
    Color3,
    /// A colour with alpha: `r`, `g`, `b`, `a`.
    Color4,
    /// A transform: translation, rotation, scale (NG-27).
    Matrix,
    /// A string or a file name.
    Text,
    /// A surface or closure (materials).
    Shader,
    /// One mesh (mesh domain, NG-21a).
    Mesh,
    /// Which elements of a mesh (mesh and tool domains).
    Selection,
    /// A strength across space, 0 to 1 (mesh and tool domains).
    Falloff,
    /// One or more curves, never carried inside `mesh` (Q1d).
    Curve,
    /// A tool definition: pipe layers, the tool and its values.
    Tool,
    /// A type added by a kit (NG-21b, NG-21c), by its name.
    Kit(String),
}

/// The built-in types and their names, in the order of NG-21 and NG-21a.
const BUILT_IN: [(PortType, &str); 16] = [
    (PortType::Number, "number"),
    (PortType::Integer, "integer"),
    (PortType::Boolean, "boolean"),
    (PortType::Vector2, "vector2"),
    (PortType::Vector3, "vector3"),
    (PortType::Vector4, "vector4"),
    (PortType::Color3, "color3"),
    (PortType::Color4, "color4"),
    (PortType::Matrix, "matrix"),
    (PortType::Text, "text"),
    (PortType::Shader, "shader"),
    (PortType::Mesh, "mesh"),
    (PortType::Selection, "selection"),
    (PortType::Falloff, "falloff"),
    (PortType::Curve, "curve"),
    (PortType::Tool, "tool"),
];

impl PortType {
    /// Every built-in type, in spec order.
    pub fn built_in() -> impl Iterator<Item = PortType> {
        BUILT_IN.iter().map(|(t, _)| t.clone())
    }

    /// The name used in commands, queries and saved data (`vector3`).
    pub fn name(&self) -> &str {
        match self {
            PortType::Kit(name) => name,
            t => BUILT_IN.iter().find(|(b, _)| b == t).map_or("", |(_, n)| n),
        }
    }

    /// The type a name stands for. A name that isn't built in is a kit
    /// type; an empty name is refused (every port is typed, NG-21).
    pub fn from_name(name: &str) -> Option<PortType> {
        let name = name.trim();
        if name.is_empty() {
            return None;
        }
        Some(
            BUILT_IN
                .iter()
                .find(|(_, n)| *n == name)
                .map_or_else(|| PortType::Kit(name.to_string()), |(t, _)| t.clone()),
        )
    }

    /// A data type carries a whole piece of data rather than a value
    /// (NG-21a): it has no components and connects only to itself. Kit
    /// types behave the same way until kits can declare more (NG-21b).
    pub fn is_data(&self) -> bool {
        matches!(
            self,
            PortType::Mesh
                | PortType::Selection
                | PortType::Falloff
                | PortType::Curve
                | PortType::Tool
                | PortType::Kit(_)
        )
    }

    /// The named components of a composed type, in order (NG-27); empty
    /// for types that aren't composed.
    pub fn components(&self) -> &'static [(&'static str, PortType)] {
        const XY: [(&str, PortType); 2] = [("x", PortType::Number), ("y", PortType::Number)];
        const XYZ: [(&str, PortType); 3] = [
            ("x", PortType::Number),
            ("y", PortType::Number),
            ("z", PortType::Number),
        ];
        const XYZW: [(&str, PortType); 4] = [
            ("x", PortType::Number),
            ("y", PortType::Number),
            ("z", PortType::Number),
            ("w", PortType::Number),
        ];
        const RGB: [(&str, PortType); 3] = [
            ("r", PortType::Number),
            ("g", PortType::Number),
            ("b", PortType::Number),
        ];
        const RGBA: [(&str, PortType); 4] = [
            ("r", PortType::Number),
            ("g", PortType::Number),
            ("b", PortType::Number),
            ("a", PortType::Number),
        ];
        const TRS: [(&str, PortType); 3] = [
            ("translation", PortType::Vector3),
            ("rotation", PortType::Vector3),
            ("scale", PortType::Vector3),
        ];
        match self {
            PortType::Vector2 => &XY,
            PortType::Vector3 => &XYZ,
            PortType::Vector4 => &XYZW,
            PortType::Color3 => &RGB,
            PortType::Color4 => &RGBA,
            PortType::Matrix => &TRS,
            _ => &[],
        }
    }

    /// Whether a wire from an output of this type may drive an input of
    /// type `to` (NG-22). Same type always; `number` into `vector3` or
    /// `color3`; `vector3` and `color3` both ways; `integer` and `boolean`
    /// into `number`. Data types connect only to the same type. No hidden
    /// conversion nodes are ever made.
    pub fn connects_to(&self, to: &PortType) -> bool {
        use PortType::*;
        self == to
            || matches!(
                (self, to),
                (Number, Vector3)
                    | (Number, Color3)
                    | (Vector3, Color3)
                    | (Color3, Vector3)
                    | (Integer, Number)
                    | (Boolean, Number)
            )
    }
}

impl fmt::Display for PortType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}
