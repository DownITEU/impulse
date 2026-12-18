use std::collections::{HashMap, HashSet};

use model::{Apply, Chord, Kind as Control};
use serde_json::Value;

use super::{Args, Blueprint, Cheat, Kind, RESTORES};
use crate::texts;

impl Blueprint {
    pub(super) fn controls(self, strings: &HashMap<String, String>, broken: &HashSet<String>) -> Vec<model::Cheat> {
        self.cheats
            .into_iter()
            .map(|raw| {
                let mut row = cheat(raw, strings);
                row.args.unkept |= self.flags & RESTORES == 0;
                if broken.contains(&row.id) {
                    row.kind = Control::Unknown;
                    row.shown.unsupported = Some(texts::text(texts::MOD_BROKEN));
                    row.hotkeys.clear();
                }
                row
            })
            .collect()
    }
}

pub(super) fn cheat(cheat: Cheat, strings: &HashMap<String, String>) -> model::Cheat {
    let translate = |text: String| strings.get(&text).cloned().unwrap_or(text);
    let raw = cheat.args;
    let mut args = model::Args {
        min: raw.min,
        max: raw.max,
        step: raw.step,
        pressed: raw.value.as_ref().and_then(numeric).unwrap_or(1.),
        unkept: cheat.flags & RESTORES == 0,
        ..Default::default()
    };
    let kind = control(cheat.kind, &raw, &mut args, cheat.instructions.as_deref()).unwrap_or(Control::Unknown);
    model::Cheat {
        id: cheat.uuid,
        key: Some(cheat.target).filter(|target| !target.is_empty()),
        name: translate(cheat.name),
        category_name: texts::category(&cheat.category),
        category: cheat.category,
        kind,
        args,
        hotkeys: if kind.slots() == 0 { Vec::new() } else { cheat.hotkeys.iter().map(|vks| Chord::from_vks(vks)).collect() },
        instructions: cheat.instructions.map(translate),
        description: cheat.description.map(translate),
        parent: None,
        shown: model::Shown { related: cheat.parent, ..Default::default() },
    }
}

fn numeric(value: &Value) -> Option<f64> {
    value.as_f64().or_else(|| value.as_str()?.parse().ok()).filter(|n| n.is_finite())
}

fn label(option: &Value) -> String {
    let value = option.get("label").filter(|l| l.is_string()).or_else(|| option.get("value")).unwrap_or(option);
    value.as_str().map(str::to_owned).unwrap_or_else(|| value.to_string())
}

fn control(kind: Kind, raw: &Args, args: &mut model::Args, instructions: Option<&str>) -> Option<Control> {
    // There is no structured flag. Only exact original instructions designate an output.
    let info = matches!(
        instructions.map(str::trim),
        Some("This mod is for information only. Changing it has no effect." | "Selecting an option does nothing.")
    );
    if matches!(kind, Kind::Number | Kind::Selection) && !info {
        args.button = match raw.button.as_ref() {
            None | Some(Value::Bool(false)) => None,
            Some(Value::String(label)) if label.eq_ignore_ascii_case("add") => Some(Apply::Add),
            Some(Value::Bool(true) | Value::String(_)) => Some(Apply::Set),
            _ => return None,
        };
    }
    Some(match kind {
        Kind::Toggle => Control::Toggle,
        Kind::Button => Control::Button,
        Kind::Number if info => Control::Readout,
        Kind::Number | Kind::Slider => {
            let start = numeric(&raw.default).unwrap_or(0.).max(args.min.unwrap_or(0.));
            args.initial = Some(args.clamp(start));
            if matches!(kind, Kind::Slider) { Control::Slider } else { Control::Number }
        }
        Kind::Selection => {
            args.options = raw.options.iter().map(label).collect();
            args.initial = Some(-1.);
            args.once = args.button.is_some() && (args.unkept || args.button == Some(Apply::Add));
            if info { Control::Readout } else { Control::Selection }
        }
        Kind::Scalar | Kind::Incremental => {
            let presets = raw.options.iter().map(numeric).collect::<Option<Vec<_>>>()?;
            if presets.is_empty() {
                return None;
            }
            let incremental = matches!(kind, Kind::Incremental);
            if incremental {
                args.once = true;
                args.button = Some(Apply::Add);
            } else {
                args.initial = Some(numeric(&raw.default).unwrap_or(1.));
            }
            args.options =
                presets.iter().map(|value| if incremental { format!("{value:+}") } else { format!("{value}{}", raw.postfix) }).collect();
            args.presets = presets;
            Control::Selection
        }
        Kind::Unknown => Control::Unknown,
    })
}
