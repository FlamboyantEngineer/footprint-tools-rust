//! What a name in the address, on the command line or in the list opens.

use footprint_tools::jedec;
use footprint_tools::{Error, lookup};

/// The title and the spec of the package that a name or a spec in TOML means.
pub(crate) fn spec(what: &str) -> Result<(String, String), Error> {
    if what.contains('=') {
        return Ok(("Linked spec".to_owned(), what.to_owned()));
    }
    if jedec::find(what).is_some() {
        return Ok((what.to_owned(), format!("jedec = \"{what}\"\n")));
    }
    let mut found = lookup::find(what)?;
    let first = found.swap_remove(0);
    Ok((first.name, first.spec.to_toml()?))
}
