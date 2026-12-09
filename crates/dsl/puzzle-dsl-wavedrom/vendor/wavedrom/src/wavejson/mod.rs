// Ported from https://github.com/coastalwhite/wavedrom-rs @ 8975d8e07b810edca143b9833b9aa9eeef5b6fd0
// (wavedrom/src/wavejson/mod.rs, MIT OR Apache-2.0, Copyright 2023 Gijs Burghoorn); Puzzle changes in the design document.
//! The definitions for the WaveJson format.
#![allow(missing_docs)]

use self::signal::SignalJson;

use crate::wavedrom::Figure;

pub mod signal;

impl SignalJson {
    pub fn from_json5(s: &str) -> Result<Self, json5::Error> {
        json5::from_str(s)
    }
}

impl From<SignalJson> for Figure {
    fn from(value: SignalJson) -> Self {
        Figure::Signal(value.into())
    }
}
