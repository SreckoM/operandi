//! The haul's reads and writes through each tool panel's own fields
//! (FreeHaul, UIC-326): one dispatch from `haul_view::Panel` to the
//! panel's `ToolFields` form. It lives here, not in `view/`, because it
//! names every tool area's form, as `panels.rs` does (docs/AREA_DEPENDENCIES.md).
use crate::form::Kind;
use crate::haul_view::{FieldInfo, Panel};
use crate::tool_form::{Bind, ToolFields};
use crate::*;

/// Runs `$f::<Fields>($args)` for the panel `$panel` serves.
macro_rules! by_panel {
    ($panel:expr, $f:ident, $($args:expr),*) => {
        match $panel {
            Panel::Live => $f::<crate::live_fields::LiveFields>($($args),*),
            Panel::Primitive => $f::<crate::primitive_panel::PrimitiveFields>($($args),*),
            Panel::Surface => $f::<crate::smooth_shift_panel::SurfaceFields>($($args),*),
            Panel::Cone => $f::<crate::cone_panel::ConeFields>($($args),*),
            Panel::Ellipsoid => $f::<crate::ellipsoid_panel::EllipsoidFields>($($args),*),
            Panel::Shape => $f::<crate::shape_panel::ShapeFields>($($args),*),
            Panel::Bridge => $f::<crate::bridge_panel::BridgeFields>($($args),*),
            Panel::Spike => $f::<crate::spike_panel::SpikeFields>($($args),*),
            Panel::Reduction => {
                $f::<crate::reduction_panel::ReductionFields>($($args),*)
            }
            Panel::EdgeInsert => $f::<crate::edge_panel::EdgeInsertFields>($($args),*),
            Panel::Draw => $f::<crate::draw_tools::DrawFields>($($args),*),
            Panel::Pen => $f::<crate::pen_interactive_ui::PenFields>($($args),*),
            Panel::SolidSketch => {
                $f::<crate::solid_sketch_ui::SolidSketchFields>($($args),*)
            }
            Panel::Sculpt => $f::<crate::sculpt_ui::SculptFields>($($args),*),
            Panel::Utility => $f::<crate::create_utility::UtilityFields>($($args),*),
            Panel::Falloff => $f::<crate::falloff_panel::FalloffFields>($($args),*),
            Panel::Background => $f::<crate::background_ui::BackgroundFields>($($args),*),
        }
    };
}

fn field_info<T: ToolFields>(app: &Operandi, key: &str) -> Option<FieldInfo> {
    let p = T::params(app)?;
    let form = T::form(app, &p);
    let field = form.fields().into_iter().find(|f| f.row.key == key)?;
    let (Bind::Number { get, .. }, Kind::Number { unit, .. }) = (&field.bind, &field.row.kind)
    else {
        return None;
    };
    Some(FieldInfo {
        value: get(&p),
        unit: *unit,
        label: field.row.label.clone(),
        greyed: field.disabled_tip.clone(),
    })
}

/// Write `value` through field `key`'s own setter and publish it. Returns
/// the value the tool then shows.
fn field_set<T: ToolFields>(app: &mut Operandi, key: &str, value: f64) -> Result<f64> {
    let p = T::params(app).ok_or("The tool isn't active")?;
    let form = T::form(app, &p);
    let field = form
        .fields()
        .into_iter()
        .find(|f| f.row.key == key)
        .ok_or_else(|| format!("{key} isn't on this tool's panel"))?;
    let Bind::Number { get, set } = &field.bind else {
        return Err(format!("{key} isn't a number"));
    };
    let mut q = p.clone();
    set(&mut q, value)?;
    T::publish(app, q)?;
    T::published(app);
    let p = T::params(app).ok_or("The tool isn't active")?;
    Ok(get(&p))
}

/// Write several values through their fields' own setters on one copy of
/// the tool's values, then publish once (FreeHaul: one update per frame).
/// A setter that refuses leaves that value as it was. Returns what each
/// field then shows, in order.
fn fields_set<T: ToolFields>(app: &mut Operandi, values: &[(String, f64)]) -> Result<Vec<f64>> {
    let p = T::params(app).ok_or("The tool isn't active")?;
    let form = T::form(app, &p);
    let fields = form.fields();
    let number = |key: &str| {
        fields.iter().find_map(|f| match &f.bind {
            Bind::Number { get, set } if f.row.key == key => Some((get.clone(), set.clone())),
            _ => None,
        })
    };
    let binds: Vec<_> = values.iter().map(|(key, _)| number(key)).collect();
    let mut q = p.clone();
    for ((_, value), bind) in values.iter().zip(&binds) {
        if let Some((_, set)) = bind {
            let _ = set(&mut q, *value);
        }
    }
    T::publish(app, q)?;
    T::published(app);
    let p = T::params(app).ok_or("The tool isn't active")?;
    Ok(values
        .iter()
        .zip(&binds)
        .map(|((_, value), bind)| bind.as_ref().map_or(*value, |(get, _)| get(&p)))
        .collect())
}

impl Operandi {
    /// Field `key` on `panel`'s form, as a haul reads it.
    pub(crate) fn panel_haul_field(&self, panel: Panel, key: &str) -> Option<FieldInfo> {
        by_panel!(panel, field_info, self, key)
    }

    /// Writes field `key` on `panel`'s form; the value it then shows.
    pub(crate) fn panel_haul_set(&mut self, panel: Panel, key: &str, value: f64) -> Result<f64> {
        by_panel!(panel, field_set, self, key, value)
    }

    /// Writes several fields on `panel`'s form, one publish.
    pub(crate) fn panel_haul_set_many(
        &mut self,
        panel: Panel,
        values: &[(String, f64)],
    ) -> Result<Vec<f64>> {
        by_panel!(panel, fields_set, self, values)
    }
}
