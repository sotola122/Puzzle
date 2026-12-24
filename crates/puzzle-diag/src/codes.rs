//! Every diagnostic code Puzzle emits. Renderer codes from the DSL crates
//! (`PKT_E_*`, `BM_E_*`, ...) are passed through unchanged and are not listed here.

pub const E_USAGE: &str = "E_USAGE";
pub const E_WORKSPACE_NOT_FOUND: &str = "E_WORKSPACE_NOT_FOUND";
pub const E_CONFIG_NOT_FOUND: &str = "E_CONFIG_NOT_FOUND";
pub const E_CONFIG_PARSE: &str = "E_CONFIG_PARSE";
pub const E_CONFIG_SCHEMA: &str = "E_CONFIG_SCHEMA";
pub const E_CONFIG_VERSION: &str = "E_CONFIG_VERSION";
pub const E_TARGET_UNKNOWN: &str = "E_TARGET_UNKNOWN";
pub const E_TARGET_CONFLICT: &str = "E_TARGET_CONFLICT";
pub const E_TARGET_ROOT: &str = "E_TARGET_ROOT";
pub const E_THEME_UNKNOWN: &str = "E_THEME_UNKNOWN";
pub const E_THEME_INVALID: &str = "E_THEME_INVALID";
pub const E_THEME_COLORS_UNKNOWN: &str = "E_THEME_COLORS_UNKNOWN";
pub const E_THEME_STYLE_UNKNOWN: &str = "E_THEME_STYLE_UNKNOWN";
pub const E_COVER_UNKNOWN: &str = "E_COVER_UNKNOWN";
pub const E_FONT_MISSING: &str = "E_FONT_MISSING";
pub const E_DOC_INCLUDE_NOT_FOUND: &str = "E_DOC_INCLUDE_NOT_FOUND";
pub const E_DOC_INCLUDE_CYCLE: &str = "E_DOC_INCLUDE_CYCLE";
pub const E_DOC_PARSE: &str = "E_DOC_PARSE";
pub const E_DOC_TITLE_MISSING: &str = "E_DOC_TITLE_MISSING";
pub const E_DOC_FRONT_MATTER: &str = "E_DOC_FRONT_MATTER";
pub const E_DOC_IMAGE_NOT_FOUND: &str = "E_DOC_IMAGE_NOT_FOUND";
pub const E_DOC_HTML_UNSUPPORTED: &str = "E_DOC_HTML_UNSUPPORTED";
pub const E_DSL_RENDER: &str = "E_DSL_RENDER";
pub const E_DSL_FILE_NOT_FOUND: &str = "E_DSL_FILE_NOT_FOUND";
pub const E_PDF_COMPILE: &str = "E_PDF_COMPILE";
pub const E_HTML_RENDER: &str = "E_HTML_RENDER";
pub const E_TOOL_DRAWIO: &str = "E_TOOL_DRAWIO";
pub const E_TOOL_CURL: &str = "E_TOOL_CURL";
pub const E_LINT_FAILURE: &str = "E_LINT_FAILURE";
pub const E_LINT_DICTIONARY: &str = "E_LINT_DICTIONARY";
pub const E_FORMAT_CHECK: &str = "E_FORMAT_CHECK";
pub const E_UNNUMBER_CHECK: &str = "E_UNNUMBER_CHECK";
pub const E_VERIFY_FAILURE: &str = "E_VERIFY_FAILURE";
pub const E_INIT_CONFLICT: &str = "E_INIT_CONFLICT";
pub const E_PREVIEW_SERVER: &str = "E_PREVIEW_SERVER";
pub const E_PREVIEW_WATCH: &str = "E_PREVIEW_WATCH";
/// The comment file of `puzzle review` could not be read, locked or written.
pub const E_REVIEW_STORE: &str = "E_REVIEW_STORE";
/// A review comment that does not exist or does not take the change.
pub const E_REVIEW_COMMENT: &str = "E_REVIEW_COMMENT";
/// `puzzle update` could not get or run the installer of the latest release.
pub const E_UPDATE_FAILURE: &str = "E_UPDATE_FAILURE";
/// This `puzzle` was not put here by the installer script.
pub const E_UPDATE_UNMANAGED: &str = "E_UPDATE_UNMANAGED";
pub const E_CLEAN_FAILURE: &str = "E_CLEAN_FAILURE";
pub const E_MIGRATE_CONFLICT: &str = "E_MIGRATE_CONFLICT";
/// A file could not be read or written.
pub const E_IO: &str = "E_IO";

// Design model (`puzzle-model`): loading and the rules shared by every domain.
pub const E_MODEL_NOT_FOUND: &str = "E_MODEL_NOT_FOUND";
pub const E_MODEL_SOURCE_NOT_FOUND: &str = "E_MODEL_SOURCE_NOT_FOUND";
pub const E_MODEL_FORMAT: &str = "E_MODEL_FORMAT";
pub const E_MODEL_PARSE: &str = "E_MODEL_PARSE";
pub const E_MODEL_SCHEMA: &str = "E_MODEL_SCHEMA";
pub const E_MODEL_RADICAL: &str = "E_MODEL_RADICAL";
pub const E_MODEL_TODO: &str = "E_MODEL_TODO";
pub const E_MODEL_ID_DUPLICATE: &str = "E_MODEL_ID_DUPLICATE";
pub const E_MODEL_ID_FORMAT: &str = "E_MODEL_ID_FORMAT";
pub const E_MODEL_REF_UNKNOWN: &str = "E_MODEL_REF_UNKNOWN";
pub const E_MODEL_LINK_UNKNOWN: &str = "E_MODEL_LINK_UNKNOWN";
pub const E_MODEL_LINK_KIND: &str = "E_MODEL_LINK_KIND";
pub const E_MODEL_VARIANT_UNKNOWN: &str = "E_MODEL_VARIANT_UNKNOWN";
// Design model: `model` fences.
pub const E_MODEL_VIEW: &str = "E_MODEL_VIEW";
pub const E_MODEL_VIEW_UNKNOWN: &str = "E_MODEL_VIEW_UNKNOWN";
pub const E_MODEL_VIEW_TARGET: &str = "E_MODEL_VIEW_TARGET";
pub const E_MODEL_VIEW_EMPTY: &str = "E_MODEL_VIEW_EMPTY";
// Design model: test.
pub const E_MODEL_TEST_SUITE: &str = "E_MODEL_TEST_SUITE";
pub const E_MODEL_TEST_ENV_CYCLE: &str = "E_MODEL_TEST_ENV_CYCLE";
pub const E_MODEL_TEST_ID_MISSING: &str = "E_MODEL_TEST_ID_MISSING";
pub const E_MODEL_TEST_ID_FLOW: &str = "E_MODEL_TEST_ID_FLOW";
pub const E_MODEL_TEST_MATRIX: &str = "E_MODEL_TEST_MATRIX";
pub const E_MODEL_TEST_COVERAGE: &str = "E_MODEL_TEST_COVERAGE";
pub const E_MODEL_TEST_QUALITY: &str = "E_MODEL_TEST_QUALITY";
pub const E_MODEL_BASIS_FORMAT: &str = "E_MODEL_BASIS_FORMAT";
pub const E_MODEL_BASIS_DOC: &str = "E_MODEL_BASIS_DOC";
pub const E_MODEL_BASIS_NOT_FOUND: &str = "E_MODEL_BASIS_NOT_FOUND";
pub const E_MODEL_BASIS_AMBIGUOUS: &str = "E_MODEL_BASIS_AMBIGUOUS";
// Design model: hardware.
pub const E_MODEL_HW_PIN_NETS: &str = "E_MODEL_HW_PIN_NETS";
pub const E_MODEL_HW_CAPABILITY: &str = "E_MODEL_HW_CAPABILITY";
pub const E_MODEL_HW_DRIVE: &str = "E_MODEL_HW_DRIVE";
pub const E_MODEL_HW_ADDRESS: &str = "E_MODEL_HW_ADDRESS";
// Design model: software.
pub const E_MODEL_SW_NONDETERMINISTIC: &str = "E_MODEL_SW_NONDETERMINISTIC";
// Design model: memory.
pub const E_MODEL_MEM_BOUNDS: &str = "E_MODEL_MEM_BOUNDS";
pub const E_MODEL_MEM_OVERLAP: &str = "E_MODEL_MEM_OVERLAP";
pub const E_MODEL_MEM_RESET: &str = "E_MODEL_MEM_RESET";
// Design model: protocol.
pub const E_MODEL_PROTO_ID: &str = "E_MODEL_PROTO_ID";
pub const E_MODEL_PROTO_REF: &str = "E_MODEL_PROTO_REF";
pub const E_MODEL_PROTO_FRAME: &str = "E_MODEL_PROTO_FRAME";
// Design model: parameters, events, glossary, records.
pub const E_MODEL_PARAM_VALUE: &str = "E_MODEL_PARAM_VALUE";
pub const E_MODEL_PARAM_KEY: &str = "E_MODEL_PARAM_KEY";
pub const E_MODEL_EVENT_CODE: &str = "E_MODEL_EVENT_CODE";
pub const E_MODEL_GLOSSARY_DUPLICATE: &str = "E_MODEL_GLOSSARY_DUPLICATE";
pub const E_MODEL_RECORD: &str = "E_MODEL_RECORD";

pub const W_CONFIG_UNUSED_FILE: &str = "W_CONFIG_UNUSED_FILE";
pub const W_DOC_EXTRA_H1: &str = "W_DOC_EXTRA_H1";
pub const W_DOC_HTML_TAG_LITERAL: &str = "W_DOC_HTML_TAG_LITERAL";
pub const W_DOC_LINK_UNRESOLVED: &str = "W_DOC_LINK_UNRESOLVED";
pub const W_LINT_RULE_UNAVAILABLE: &str = "W_LINT_RULE_UNAVAILABLE";
pub const W_FORMAT_SKIPPED: &str = "W_FORMAT_SKIPPED";
pub const W_PDF_COMPILE: &str = "W_PDF_COMPILE";
/// A fence of a DSL kind whose renderer is not available yet; it is output as code.
pub const W_DSL_UNAVAILABLE: &str = "W_DSL_UNAVAILABLE";
// Design model warnings, shown by `puzzle model check` only.
pub const W_MODEL_REQ_UNVERIFIED: &str = "W_MODEL_REQ_UNVERIFIED";
pub const W_MODEL_TEST_QUALITY_GAP: &str = "W_MODEL_TEST_QUALITY_GAP";
pub const W_MODEL_SW_CYCLE: &str = "W_MODEL_SW_CYCLE";
pub const W_MODEL_SW_UNREACHABLE: &str = "W_MODEL_SW_UNREACHABLE";
pub const W_MODEL_HAZARD_UNMITIGATED: &str = "W_MODEL_HAZARD_UNMITIGATED";
