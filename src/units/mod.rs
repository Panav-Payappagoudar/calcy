//! Explicit unit conversion subsystem across 8 physical and data categories.

pub mod conversion;

pub use conversion::{
    ConversionResult, UnitCategory, UnitCategorySummary, UnitError, category_summaries,
    completion_unit_names, convert_value, looks_like_conversion, try_convert,
};
