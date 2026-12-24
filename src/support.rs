//! Helpers that many files use.
//!
//! Upstream: none

use std::sync::{Arc, Weak};

use php2rs_compatibility_tools::value::{Thrown, Value};
use php2rs_phpcr_phpcr::{ExceptionClass, exception, node_of};

/// The object behind a weak reference to a part of the session.
///
/// PHP keeps the session as long as one of its items exists. Here the user
/// must keep it.
pub fn alive<T: ?Sized>(reference: &Weak<T>) -> Result<Arc<T>, Thrown> {
    reference.upgrade().ok_or_else(|| {
        Thrown::new(
            "LogicException",
            "The session of this object does not exist any more. Keep the session while you use its items.",
            0,
        )
    })
}

/// `"$value"`: the text of a value.
///
/// # Errors
///
/// The error of PHP for an object without a text.
pub fn text(value: &Value) -> Result<String, Thrown> {
    if matches!(value, Value::Array(_)) {
        return Ok("Array".to_owned());
    }
    value
        .to_php_string_or_stringable()
        .map(|text| text.to_string_lossy().into_owned())
        .ok_or_else(|| {
            Thrown::new(
                "Error",
                format!(
                    "Object of class {} could not be converted to string",
                    value.debug_type()
                ),
                0,
            )
        })
}

/// Whether `catch (\Exception)` gets the error.
pub fn is_exception(thrown: &Thrown) -> bool {
    !exception::is_a(&thrown.class, "Error")
}

/// Gives an error of class `From` the class `To`, and keeps the first error
/// as the previous one.
pub fn rethrow<T, From: ExceptionClass, To: ExceptionClass>(
    result: Result<T, Thrown>,
) -> Result<T, Thrown> {
    result.map_err(|error| {
        if From::is_class_of(&error) {
            To::thrown_from(error.message.clone(), error.code, Some(error))
        } else {
            error
        }
    })
}

/// `$a === $b`, also for nodes, for which each value has its own object.
pub fn identical(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len()
                && a.iter()
                    .zip(b.iter())
                    .all(|((a_key, a), (b_key, b))| a_key == b_key && identical(a, b))
        }
        (Value::Object(_), Value::Object(_)) => match (node_of(a), node_of(b)) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => a.identical(b),
        },
        _ => a.identical(b),
    }
}

/// The values of a list, or the value itself.
pub fn values(value: &Value) -> Vec<Value> {
    match value {
        Value::Array(array) => array.values().cloned().collect(),
        value => vec![value.clone()],
    }
}

/// The value of an optional path helper, which gives an error instead of
/// `None` when it is called with `throw`.
pub fn path(result: Result<Option<String>, Thrown>) -> Result<String, Thrown> {
    result.map(Option::unwrap_or_default)
}

/// The error of PHP for a typed property that has no value yet.
pub fn uninitialized(property: &str) -> Thrown {
    Thrown::new(
        "Error",
        format!("Typed property {property} must not be accessed before initialization"),
        0,
    )
}
