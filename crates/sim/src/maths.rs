//! The maths whose last digit depends on the machine's maths library.
//!
//! The system's `atan2`, `cos`, `sin` and `powf` may round differently between, say, a
//! Mac and a Linux server, and one bit is enough to send a fight another way.
//! The `libm` crate computes them in Rust, the same everywhere. glam's `libm`
//! feature does this for the angles glam itself takes. Square roots and the four
//! operations are exact by the float standard, so they stay as they are.

/// The angle, in radians, of the point `x` across and `y` up.
pub(crate) fn atan2(y: f32, x: f32) -> f32 {
    libm::atan2f(y, x)
}

pub(crate) fn cos(radians: f32) -> f32 {
    libm::cosf(radians)
}

pub(crate) fn sin(radians: f32) -> f32 {
    libm::sinf(radians)
}

pub(crate) fn powf(base: f32, exponent: f32) -> f32 {
    libm::powf(base, exponent)
}
