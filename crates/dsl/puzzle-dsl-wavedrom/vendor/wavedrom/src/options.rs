// Ported from https://github.com/coastalwhite/wavedrom-rs @ 8975d8e07b810edca143b9833b9aa9eeef5b6fd0
// (wavedrom/src/options.rs, MIT OR Apache-2.0, Copyright 2023 Gijs Burghoorn); Puzzle changes in the design document.
macro_rules! replace_default {
    ($property_type:ty) => {
        <$property_type>::default()
    };
    ($_:ty, $default_value:expr) => {
        $default_value
    };
}

macro_rules! define_options {
    (
        $(#[$struct_doc:meta])*
        $([$copy:meta])?
        $struct_name:ident,

        $(#[$opt_struct_doc:meta])*
        $opt_struct_name:ident {
            $(
                $(#[$property_doc:meta])*
                $property_name:ident: $property_type:ty$([$opt_property_type:ty])? $(=> $property_default_value:expr)?
            ),+ $(,)?
        }
    ) => (
        #[derive(Debug, Clone)]
        $(
        #[$struct_doc]
        )*
        pub struct $struct_name {
            $(
            $(
            #[$property_doc]
            )*
            pub $property_name: $property_type,
            )+
        }

        impl Default for $struct_name {
            fn default() -> Self {
                Self {
                    $(
                    $property_name: replace_default!($property_type$(, $property_default_value)?),
                    )+
                }
            }
        }
    )
}
