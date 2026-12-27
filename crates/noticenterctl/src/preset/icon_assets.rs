//! Explicit icon references shared by preset import and export

use std::fmt::Write;

use anyhow::Result;
use toml::Value;

pub(super) fn visit_icon_assets(
    document: &Value,
    mut visit: impl FnMut(&str, &str) -> Result<()>,
) -> Result<()> {
    visit_value(document, &mut String::new(), &mut visit)
}

fn visit_value(
    value: &Value,
    slot: &mut String,
    visit: &mut impl FnMut(&str, &str) -> Result<()>,
) -> Result<()> {
    // Reuse the diagnostic path across siblings and borrow asset names from the document
    let prefix_len = slot.len();
    match value {
        Value::Table(table) => {
            for (key, child) in table {
                if prefix_len != 0 {
                    slot.push('.');
                }
                slot.push_str(key);
                if key == "icon_asset" {
                    if let Some(asset) = child
                        .as_str()
                        .map(str::trim)
                        .filter(|name| !name.is_empty())
                    {
                        visit(slot, asset)?;
                    }
                }
                visit_value(child, slot, visit)?;
                slot.truncate(prefix_len);
            }
        }
        Value::Array(items) => {
            for (index, child) in items.iter().enumerate() {
                write!(slot, "[{index}]")?;
                visit_value(child, slot, visit)?;
                slot.truncate(prefix_len);
            }
        }
        _ => {}
    }
    Ok(())
}
