//! The prefixes of IPC names that the families know. In some of them the prefix chooses the leads and
//! with them the lands, so one that is not known there is an error, not a guess.

use super::HeaderKind;
use ecad_model::Diagnostic;

use crate::spec::Family;
use crate::{Error, codes};

impl Family {
    /// The prefixes that this family knows, for a choice in a form. Those of a `chip_array` are the
    /// ends of a prefix, behind what it is an array of: `RESCAV` ends in `CAV`. Empty for a family
    /// without a prefix, and for `custom`, which takes any.
    ///
    /// In `small_outline`, `chip_carrier`, `grid_array`, `dual_in_line`, `header`, `chip_array` and
    /// `standoff` the prefix chooses the leads or the whole part, and any other one is an error. In the
    /// rest it chooses no more than the look and the polarity, and another one gets a note.
    ///
    /// ```
    /// use footprint_tools::spec::Family;
    ///
    /// let family = Family::SmallOutline { prefix: "SOJ".into(), pins: 32 };
    /// assert!(family.prefixes().contains(&"SOTFL"));
    /// ```
    pub fn prefixes(&self) -> &'static [&'static str] {
        match self {
            Family::GullWingDual { .. }
            | Family::GullWingQuad { .. }
            | Family::NoLeadDual { .. }
            | Family::NoLeadQuad { .. }
            | Family::Bga { .. }
            | Family::Custom { .. } => &[],
            Family::Chip { .. } => &[
                "RESC", "CAPC", "CAPPC", "INDC", "FUSC", "DIOC", "DIONC", "LEDC", "BEADC", "THRMC",
                "VARC",
            ],
            Family::MoldedFlat { .. } => &[
                "SODFL", "SOD", "DIOM", "DIONM", "CAPM", "CAPMP", "CAPPM", "INDM", "INDPM", "FUSM",
                "LEDM", "RESM",
            ],
            Family::Melf { .. } => &["RESMELF", "DIOMELF", "CAPMELF", "INDMELF", "MELF"],
            Family::Can { .. } => &["CAPAE", "XTAL", "INDS"],
            Family::Dfn { .. } => &[
                "DIODFN", "TRXDFN", "RESDFN", "CAPDFN", "INDDFN", "FUSDFN", "LEDDFN", "XTALDFN",
                "OSCDFN",
            ],
            Family::ChipArray { .. } => &["CAV", "SC", "LCC", "CAF", "SF", "CAXE", "CAXS"],
            Family::ChipFeedthrough { .. } => &["CAPFT"],
            Family::CornerConcave { .. } => &["OSCCC"],
            Family::SmallOutline { .. } => &[
                "SOJ", "SOTFL", "SOL", "DIPB", "CFP", "OSCJ", "OSCL", "LEDSOL", "LEDSOFL",
            ],
            Family::ChipCarrier { .. } => &["PLCC", "PLCCS", "LCC", "LCCS", "CQFP"],
            Family::Tab { .. } => &["TO"],
            Family::GridArray { .. } => &["BGA", "BGAS", "CGA", "PCGA", "LGA", "PGA"],
            Family::Axial { .. } => &[
                "RESAD", "RESAR", "CAPAD", "CAPAR", "CAPPAD", "CAPPAR", "DIOAD", "DIOAR", "INDAD",
                "INDAR", "FUSAD", "FUSAR", "JUMP",
            ],
            Family::Radial { .. } => &[
                "CAPRD", "CAPPRD", "CAPRR", "CAPRB", "RESRD", "RESRR", "INDRD", "INDRR", "DIORD",
                "FUSRR", "FUSRB", "VARRD", "VARRB", "THRMRB", "XTALR", "LEDRD", "LEDRR",
            ],
            Family::DualInLine { .. } => &["DIP", "CDIP", "DIPC", "DIPS", "OSC"],
            Family::SingleInLine { .. } => &["SIP", "ZIP", "TO", "RESSIP"],
            Family::Flange { .. } | Family::RoundCan { .. } => &["TO", "BR"],
            Family::Header { .. } => HeaderKind::PREFIXES,
            Family::TestPoint { .. } => &["TPC", "TPR"],
            Family::Standoff { .. } => &["STDI", "STDE", "SPC", "STDIRA", "SPCRA", "SPCPRA"],
        }
    }

    /// Whether the prefix chooses the leads.
    fn is_formed_by_prefix(&self) -> bool {
        matches!(
            self,
            Family::SmallOutline { .. }
                | Family::ChipCarrier { .. }
                | Family::GridArray { .. }
                | Family::DualInLine { .. }
                | Family::Header { .. }
                | Family::ChipArray { .. }
                | Family::Standoff { .. }
        )
    }

    /// Checks the prefix. It gives a note on one that the family does not know.
    ///
    /// # Errors
    /// When it is a known one but for the case of its letters, or not known where it chooses the
    /// leads.
    pub(crate) fn check_prefix(&self) -> Result<Option<Diagnostic>, Error> {
        let (known, Some(own)) = (self.prefixes(), self.prefix()) else {
            return Ok(None);
        };
        let ends = matches!(self, Family::ChipArray { .. });
        let is = |own: &str, p: &str| if ends { own.ends_with(p) } else { own == p };
        if known.is_empty() || known.iter().any(|p| is(own, p)) {
            return Ok(None);
        }
        let upper = own.to_ascii_uppercase();
        if known.iter().any(|p| is(&upper, p)) {
            return Err(Error::field(
                "family.prefix",
                format!("family.prefix is {own:?}: it is written {upper:?}"),
            ));
        }
        let which = if ends { "it ends in" } else { "it is" };
        let list = known.join(", ");
        if self.is_formed_by_prefix() {
            return Err(Error::field(
                "family.prefix",
                format!(
                    "family.prefix {own:?} does not say which leads the package has: {which} one \
                     of {list}. The footprint can have any name of its own"
                ),
            ));
        }
        let text = format!(
            "family.prefix {own:?} is not known to this family and only names the part; known are {list}"
        );
        Ok(Some(
            Diagnostic::warning(codes::UNKNOWN_PREFIX, text).about(own),
        ))
    }

    /// Whether every other position of a grid is left out: those of `BGAS` always are, as IPC-7352
    /// names a staggered grid of balls.
    pub fn is_staggered(&self) -> bool {
        match self {
            Family::GridArray {
                prefix, staggered, ..
            } => *staggered || prefix == "BGAS",
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use crate::spec::Family;
    use crate::{Pick, Spec, generate, jedec};

    #[test]
    fn every_built_in_prefix_is_known() {
        for outline in jedec::outlines() {
            let family = outline.family();
            assert_eq!(family.check_prefix(), Ok(None), "{}", outline.id);
        }
    }

    /// FP-FAM-7.10: what is counted is what is made.
    #[test]
    fn a_staggered_grid_counts_the_balls_it_has() {
        for (prefix, staggered, missing, count) in [
            ("BGAS", false, "", 32),
            ("BGAS", true, "", 32),
            ("LGA", false, "", 64),
            ("LGA", true, "", 32),
            ("BGAS", false, "'A1:B2'", 30),
        ] {
            let text = format!(
                "family = {{ type = 'grid_array', prefix = '{prefix}', rows = 8, cols = 8, \
                 staggered = {staggered} }}\n\
                 dims = {{ A = 1.6, A1 = 0.3, b = 0.4, D = 9.0, E = 9.0, e = 1.0 }}\n\
                 pins = {{ missing = [{missing}] }}"
            );
            let spec = Spec::from_toml(&text).expect("a spec");
            let made = generate(&spec, Pick::Nom, &BTreeMap::new()).expect("generates");
            assert_eq!(made.footprint.lands.len(), count, "{text}");
            let family: Family = spec.family.expect("a family");
            let gone = crate::pinmap::missing_of_grid(&family, &spec.pins.missing);
            assert_eq!(family.positions() - gone, count, "{text}");
        }
    }
}
