//! Errors returned to the agent (always English).

use std::fmt;

#[derive(Debug)]
pub struct CliError(pub String);

pub type R<T> = Result<T, CliError>;

impl CliError {
    pub fn new(msg: impl Into<String>) -> Self {
        CliError(msg.into())
    }
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<anyhow::Error> for CliError {
    fn from(e: anyhow::Error) -> Self {
        tracing::error!(error = %e, "internal error");
        CliError(format!("internal error: {e}"))
    }
}

/// Friendly text for known unique constraints; `None` for anything else.
pub fn constraint_message(constraint: &str) -> Option<&'static str> {
    Some(match constraint {
        "cars_vin_uq" => "This customer already has a car with that VIN.",
        "cars_plate_uq" => "This customer already has a car with that registration plate.",
        "customers_cui_uq" => "A customer with that CUI already exists in this service.",
        "service_members_active_uq" => "That email is already a member of this service.",
        "catalog_items_name_uq" => "A catalog item with that name already exists.",
        _ => return None,
    })
}

impl From<sqlx::Error> for CliError {
    fn from(e: sqlx::Error) -> Self {
        if let sqlx::Error::Database(db) = &e {
            if db.is_unique_violation() {
                if let Some(m) = db.constraint().and_then(constraint_message) {
                    return CliError(m.to_string());
                }
                return CliError("That value already exists.".into());
            }
            if db.is_check_violation() {
                return CliError(format!("A value is out of the allowed range ({}).", db.constraint().unwrap_or("check")));
            }
        }
        tracing::error!(error = %e, "database error");
        CliError("internal database error".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_constraints_have_messages() {
        assert!(constraint_message("cars_vin_uq").unwrap().contains("VIN"));
        assert!(constraint_message("cars_plate_uq").unwrap().contains("plate"));
        assert!(constraint_message("nope").is_none());
    }
}
