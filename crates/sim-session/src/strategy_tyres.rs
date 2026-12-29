//! Opt-in compound catalog. No existing asset or tyre equation is changed.
use crate::race_setup::{RaceClass, Resolved};
use sim_core::ConsumablesConfig;
use sim_vehicle::TyreCompoundFile;

/// An immutable, bundled tyre recipe. The exact asset bytes participate in the resume identity.
#[derive(Clone, Debug, PartialEq)]
pub struct InitialCompound {
    pub id: u32,
    pub source: String,
}

pub(crate) fn source(id: u32) -> Option<&'static str> {
    Some(match id {
        1 => include_str!("../../../assets/tyres/gt_slick_medium.tyre.json"),
        2 => include_str!("../../../assets/tyres/gt_rain.tyre.json"),
        3 => include_str!("../../../assets/tyres/road_summer.tyre.json"),
        4 => include_str!("../../../assets/tyres/gt_slick_soft.tyre.json"),
        5 => include_str!("../../../assets/tyres/gt_slick_hard.tyre.json"),
        6 => include_str!("../../../assets/tyres/formula_soft.tyre.json"),
        7 => include_str!("../../../assets/tyres/formula_medium.tyre.json"),
        8 => include_str!("../../../assets/tyres/formula_hard.tyre.json"),
        _ => return None,
    })
}
pub(crate) fn allowed(class: RaceClass, rain: bool, id: u32) -> bool {
    match (class, rain) {
        (RaceClass::Road, _) => id == 3,
        (RaceClass::Gt3 | RaceClass::Formula, true) => id == 2,
        (RaceClass::Gt3, false) => matches!(id, 1 | 4 | 5),
        (RaceClass::Formula, false) => matches!(id, 6..=8),
        _ => false,
    }
}
pub(crate) fn rain(race: &Resolved) -> bool {
    race.config.surface_condition == sim_track::surface::SurfaceCondition::LightRainWithWets
}
impl Resolved {
    /// Set explicit opt-in per-car tyre recipes before constructing the race.
    /// The first calibration caller chooses IDs; the strategy planner will own this choice later.
    pub fn set_initial_compounds(&mut self, ids: &[u32]) -> Result<(), String> {
        if ids.len() != self.field.len() {
            return Err("compound count does not match field".into());
        }
        let mut recipes = Vec::with_capacity(ids.len());
        for (slot, &id) in self.field.iter().zip(ids) {
            if !allowed(slot.class, rain(self), id) {
                return Err(format!("illegal compound {id} for class/weather"));
            }
            let json = source(id).ok_or_else(|| "unknown compound".to_string())?;
            TyreCompoundFile::from_json_str(json).map_err(|e| e.to_string())?;
            recipes.push(InitialCompound {
                id,
                source: json.to_string(),
            });
        }
        self.strategy_catalog = Some(
            (1..=8)
                .map(|id| InitialCompound {
                    id,
                    source: source(id).expect("bundled catalog").to_string(),
                })
                .collect(),
        );
        self.config.strategy_v2 = true;
        for p in &mut self.parts {
            p.config.strategy_v2 = true;
        }
        self.initial_compounds = Some(recipes);
        Ok(())
    }
    pub(crate) fn check_initial_compounds(&self) -> Result<(), String> {
        match (
            self.config.strategy_v2,
            &self.initial_compounds,
            &self.strategy_catalog,
        ) {
            (false, None, None) => Ok(()),
            (true, Some(recipes), Some(catalog))
                if recipes.len() == self.field.len() && catalog.len() == 8 =>
            {
                if catalog
                    .iter()
                    .enumerate()
                    .any(|(i, p)| p.id != (i + 1) as u32 || source(p.id) != Some(p.source.as_str()))
                {
                    return Err("stale replacement catalog".into());
                }
                for (slot, recipe) in self.field.iter().zip(recipes) {
                    if !allowed(slot.class, rain(self), recipe.id)
                        || source(recipe.id) != Some(recipe.source.as_str())
                    {
                        return Err("invalid or stale compound recipe".into());
                    }
                }
                Ok(())
            }
            _ => Err("strategy_v2 requires exact initial compound recipes".into()),
        }
    }
    /// Apply a recipe to the old per-car spawn configuration, before wear scaling.
    pub(crate) fn initial_tyre(
        &self,
        i: usize,
        base: ConsumablesConfig,
    ) -> Result<(ConsumablesConfig, f64), String> {
        let Some(recipes) = self.initial_compounds.as_ref() else {
            return Ok((base, 1.0));
        };
        let recipe = &recipes[i];
        let params = TyreCompoundFile::from_json_str(&recipe.source)
            .map_err(|e| e.to_string())?
            .params;
        let ratio = params.k_wear_per_j
            / base
                .compound
                .ok_or_else(|| "missing base tyre".to_string())?
                .k_wear_per_j;
        Ok((
            ConsumablesConfig {
                compound: Some(params),
                compound_id: recipe.id,
                ..base
            },
            ratio,
        ))
    }
}

#[cfg(feature = "snapshot-tools")]
sim_snapshot::state_record!(InitialCompound { 1 => id, 2 => source });
