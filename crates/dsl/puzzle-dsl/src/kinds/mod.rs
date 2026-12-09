//! One module per kind. Each holds the glue between `puzzle-dsl` and one
//! renderer crate: a `KindRenderer` that turns a `Request` into a `Rendered`.
//!
//! Each module calls the entry function of its renderer crate:
//!
//! | module | crate | function to call |
//! | --- | --- | --- |
//! | `mermaid` | `puzzle-dsl-mermaid` | `render(&Request)` |
//! | `packet`, `registermap`, `memorymap`, `dipsw` | `puzzle-dsl-wireglyph` | `render_packet`, `render_register_map`, `render_memory_map`, `render_dipsw` |
//! | `apidoc` | `puzzle-dsl-tessaline` | `render(&Request)`, `references(&str)`, `stylesheet(&Palette)` |
//! | `wavedrom` | `puzzle-dsl-wavedrom` | `render(&Request)` |

use puzzle_diag::Diagnostics;
use puzzle_dsl_core::{Rendered, Request};

use crate::classify::Kind;

pub(crate) mod apidoc;
mod dipsw;
mod memorymap;
mod mermaid;
mod packet;
mod registermap;
mod wavedrom;

/// The code beautiful-mermaid reports for a source that belongs to Wireglyph.
pub(crate) const BM_E_ROUTE_WIREGYPH: &str = "BM_E_ROUTE_WIREGYPH";

/// Renders the descriptions of one kind.
pub(crate) trait KindRenderer: Sync {
    fn render(&self, request: &Request<'_>) -> Result<Rendered, Diagnostics>;

    /// Relative paths of the files the description reads.
    fn references(&self, _source: &str) -> Vec<String> {
        Vec::new()
    }
}

/// The set of renderers `render` dispatches over.
pub(crate) trait KindRegistry {
    fn get(&self, kind: Kind) -> &dyn KindRenderer;
}

/// The renderers of this build.
pub(crate) struct Registry;

impl Registry {
    pub(crate) fn builtin() -> Registry {
        Registry
    }
}

impl KindRegistry for Registry {
    fn get(&self, kind: Kind) -> &dyn KindRenderer {
        match kind {
            Kind::Mermaid => &mermaid::Mermaid,
            Kind::Packet => &packet::Packet,
            Kind::RegisterMap => &registermap::RegisterMap,
            Kind::MemoryMap => &memorymap::MemoryMap,
            Kind::Dipsw => &dipsw::Dipsw,
            Kind::ApiDoc => &apidoc::ApiDoc,
            Kind::WaveDrom => &wavedrom::WaveDrom,
        }
    }
}
