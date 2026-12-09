/// A `Regex` compiled once, at first use.
macro_rules! re {
    ($pattern:expr) => {{
        static RE: ::std::sync::OnceLock<::regex::Regex> = ::std::sync::OnceLock::new();
        RE.get_or_init(|| ::puzzle_dsl_core::static_regex($pattern))
    }};
}
